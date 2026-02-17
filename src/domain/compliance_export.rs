use crate::domain::rbac::{BindingScope, RbacAuditEvent};
use crate::domain::token_governance::{TokenAuditEvent, TokenScope};
use crate::endpoint_policy::EndpointAuditEvent;
use std::collections::VecDeque;
use std::hash::{Hash, Hasher};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetentionControls {
    pub max_snapshot_count: usize,
    pub snapshot_ttl: Duration,
}

impl RetentionControls {
    pub fn new(
        max_snapshot_count: usize,
        snapshot_ttl: Duration,
    ) -> Result<Self, ComplianceExportError> {
        if max_snapshot_count == 0 || snapshot_ttl.is_zero() {
            return Err(ComplianceExportError::InvalidRetentionControls);
        }
        Ok(Self {
            max_snapshot_count,
            snapshot_ttl,
        })
    }
}

impl Default for RetentionControls {
    fn default() -> Self {
        Self {
            max_snapshot_count: 16,
            snapshot_ttl: Duration::from_secs(7 * 24 * 60 * 60),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum AuditSource {
    Rbac,
    Token,
    EndpointPolicy,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AuditStreamRecord {
    pub sequence: u64,
    pub source: AuditSource,
    pub action: String,
    pub principal_id: String,
    pub scope: String,
    pub detail: String,
    pub recorded_at_unix_ms: u128,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedAuditSnapshot {
    pub snapshot_id: u64,
    pub created_at_unix_ms: u128,
    pub record_count: usize,
    pub signature: String,
    pub records: Vec<AuditStreamRecord>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ComplianceExportError {
    #[error("retention controls are invalid")]
    InvalidRetentionControls,
    #[error("signing secret must be non-empty")]
    InvalidSigningSecret,
    #[error("system clock arithmetic overflow")]
    ClockOverflow,
}

#[derive(Debug, Clone)]
pub struct ComplianceExportStore {
    retention: RetentionControls,
    signing_secret: String,
    next_sequence: u64,
    next_snapshot_id: u64,
    stream: Vec<AuditStreamRecord>,
    snapshots: VecDeque<SignedAuditSnapshot>,
}

impl ComplianceExportStore {
    pub fn new(
        retention: RetentionControls,
        signing_secret: impl AsRef<str>,
    ) -> Result<Self, ComplianceExportError> {
        let retention =
            RetentionControls::new(retention.max_snapshot_count, retention.snapshot_ttl)?;
        let signing_secret = signing_secret.as_ref().trim().to_string();
        if signing_secret.is_empty() {
            return Err(ComplianceExportError::InvalidSigningSecret);
        }

        Ok(Self {
            retention,
            signing_secret,
            next_sequence: 1,
            next_snapshot_id: 1,
            stream: Vec::new(),
            snapshots: VecDeque::new(),
        })
    }

    pub fn ingest_rbac_events(
        &mut self,
        events: &[RbacAuditEvent],
        recorded_at: SystemTime,
    ) -> Result<usize, ComplianceExportError> {
        let recorded_at_unix_ms = to_unix_millis(recorded_at)?;
        for event in events {
            self.push_record(
                AuditSource::Rbac,
                format!("{:?}", event.action),
                event.principal_id.clone(),
                format_binding_scope(event.scope),
                event.detail.clone(),
                recorded_at_unix_ms,
            );
        }
        Ok(events.len())
    }

    pub fn ingest_token_events(
        &mut self,
        events: &[TokenAuditEvent],
        recorded_at: SystemTime,
    ) -> Result<usize, ComplianceExportError> {
        let recorded_at_unix_ms = to_unix_millis(recorded_at)?;
        for event in events {
            self.push_record(
                AuditSource::Token,
                format!("{:?}", event.action),
                event.principal_id.clone(),
                format_token_scope(event.scope),
                format!("token_id={:?}; {}", event.token_id, event.detail),
                recorded_at_unix_ms,
            );
        }
        Ok(events.len())
    }

    pub fn ingest_endpoint_events(
        &mut self,
        events: &[EndpointAuditEvent],
        recorded_at: SystemTime,
    ) -> Result<usize, ComplianceExportError> {
        let recorded_at_unix_ms = to_unix_millis(recorded_at)?;
        for event in events {
            self.push_record(
                AuditSource::EndpointPolicy,
                format!("{:?}", event.action),
                event.actor_owner_id.clone(),
                format!("endpoint:{}", event.endpoint_name),
                format!(
                    "resource_owner={}; reason={}",
                    event.resource_owner_id, event.reason
                ),
                recorded_at_unix_ms,
            );
        }
        Ok(events.len())
    }

    pub fn audit_stream(&self) -> &[AuditStreamRecord] {
        &self.stream
    }

    pub fn audit_stream_since(&self, sequence: u64) -> Vec<AuditStreamRecord> {
        self.stream
            .iter()
            .filter(|record| record.sequence > sequence)
            .cloned()
            .collect()
    }

    pub fn create_signed_snapshot(
        &mut self,
        now: SystemTime,
    ) -> Result<SignedAuditSnapshot, ComplianceExportError> {
        self.enforce_retention(now)?;

        let now_ms = to_unix_millis(now)?;
        let cutoff = now
            .checked_sub(self.retention.snapshot_ttl)
            .ok_or(ComplianceExportError::ClockOverflow)?;
        let cutoff_ms = to_unix_millis(cutoff)?;
        let records: Vec<AuditStreamRecord> = self
            .stream
            .iter()
            .filter(|record| record.recorded_at_unix_ms >= cutoff_ms)
            .cloned()
            .collect();

        let snapshot_id = self.next_snapshot_id;
        self.next_snapshot_id = self
            .next_snapshot_id
            .checked_add(1)
            .ok_or(ComplianceExportError::ClockOverflow)?;

        let signature = sign_snapshot(&self.signing_secret, snapshot_id, now_ms, &records);
        let snapshot = SignedAuditSnapshot {
            snapshot_id,
            created_at_unix_ms: now_ms,
            record_count: records.len(),
            signature,
            records,
        };

        self.snapshots.push_back(snapshot.clone());
        while self.snapshots.len() > self.retention.max_snapshot_count {
            self.snapshots.pop_front();
        }

        Ok(snapshot)
    }

    pub fn verify_snapshot(&self, snapshot: &SignedAuditSnapshot) -> bool {
        let expected = sign_snapshot(
            &self.signing_secret,
            snapshot.snapshot_id,
            snapshot.created_at_unix_ms,
            &snapshot.records,
        );
        expected == snapshot.signature && snapshot.record_count == snapshot.records.len()
    }

    pub fn snapshots(&self) -> Vec<SignedAuditSnapshot> {
        self.snapshots.iter().cloned().collect()
    }

    fn enforce_retention(&mut self, now: SystemTime) -> Result<(), ComplianceExportError> {
        let now_ms = to_unix_millis(now)?;
        let ttl_ms = self.retention.snapshot_ttl.as_millis();
        self.snapshots
            .retain(|snapshot| now_ms.saturating_sub(snapshot.created_at_unix_ms) <= ttl_ms);

        while self.snapshots.len() > self.retention.max_snapshot_count {
            self.snapshots.pop_front();
        }
        Ok(())
    }

    fn push_record(
        &mut self,
        source: AuditSource,
        action: String,
        principal_id: String,
        scope: String,
        detail: String,
        recorded_at_unix_ms: u128,
    ) {
        let sequence = self.next_sequence;
        self.next_sequence = self.next_sequence.saturating_add(1);
        self.stream.push(AuditStreamRecord {
            sequence,
            source,
            action,
            principal_id,
            scope,
            detail,
            recorded_at_unix_ms,
        });
    }
}

fn sign_snapshot(
    signing_secret: &str,
    snapshot_id: u64,
    created_at_unix_ms: u128,
    records: &[AuditStreamRecord],
) -> String {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    signing_secret.hash(&mut hasher);
    snapshot_id.hash(&mut hasher);
    created_at_unix_ms.hash(&mut hasher);
    for record in records {
        record.hash(&mut hasher);
    }
    format!("{:016x}", hasher.finish())
}

fn to_unix_millis(time: SystemTime) -> Result<u128, ComplianceExportError> {
    let duration = time
        .duration_since(UNIX_EPOCH)
        .map_err(|_| ComplianceExportError::ClockOverflow)?;
    Ok(duration.as_millis())
}

fn format_binding_scope(scope: BindingScope) -> String {
    match scope {
        BindingScope::Workspace(workspace_id) => format!("workspace:{:?}", workspace_id),
        BindingScope::Project(project_id) => format!("project:{:?}", project_id),
    }
}

fn format_token_scope(scope: TokenScope) -> String {
    match scope {
        TokenScope::Workspace(workspace_id) => format!("workspace:{:?}", workspace_id),
        TokenScope::Project(project_id) => format!("project:{:?}", project_id),
    }
}

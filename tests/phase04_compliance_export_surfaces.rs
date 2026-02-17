use grip::domain::compliance_export::{AuditSource, ComplianceExportStore, RetentionControls};
use grip::domain::id::{ProjectId, WorkspaceId};
use grip::domain::rbac::{BindingScope, RbacAuditEvent};
use grip::domain::token_governance::{TokenAuditAction, TokenAuditEvent, TokenScope};
use grip::endpoint_policy::{EndpointAuditAction, EndpointAuditEvent};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[test]
fn compliance_export_ingests_audit_stream_from_rbac_token_and_endpoint_sources() {
    let mut export_store = ComplianceExportStore::new(
        RetentionControls::new(8, Duration::from_secs(3600)).expect("retention controls"),
        "phase04-signing-key",
    )
    .expect("export store should initialize");

    let workspace_scope =
        BindingScope::Workspace(WorkspaceId::try_from(1001_u64).expect("workspace id"));
    let token_scope = TokenScope::Project(ProjectId::try_from(2001_u64).expect("project id"));

    let rbac_events = vec![RbacAuditEvent {
        action: grip::domain::rbac::AuditAction::BindRoleTemplate,
        principal_id: "alice".to_string(),
        scope: workspace_scope,
        detail: "role_template=WorkspaceAdmin".to_string(),
    }];
    let token_events = vec![TokenAuditEvent {
        action: TokenAuditAction::Issue,
        principal_id: "alice".to_string(),
        scope: token_scope,
        token_id: grip::domain::id::TokenId::try_from(1_u64).expect("token id"),
        detail: "ttl_secs=3600".to_string(),
    }];
    let endpoint_events = vec![EndpointAuditEvent::ownership_mismatch(
        EndpointAuditAction::Create,
        "alice",
        "bob",
        "phase04-app",
    )];

    let now = UNIX_EPOCH + Duration::from_secs(10_000);
    export_store
        .ingest_rbac_events(&rbac_events, now)
        .expect("rbac events should ingest");
    export_store
        .ingest_token_events(&token_events, now)
        .expect("token events should ingest");
    export_store
        .ingest_endpoint_events(&endpoint_events, now)
        .expect("endpoint events should ingest");

    let stream = export_store.audit_stream();
    assert_eq!(stream.len(), 3);
    assert_eq!(stream[0].source, AuditSource::Rbac);
    assert_eq!(stream[1].source, AuditSource::Token);
    assert_eq!(stream[2].source, AuditSource::EndpointPolicy);
    assert_eq!(stream[0].sequence, 1);
    assert_eq!(stream[1].sequence, 2);
    assert_eq!(stream[2].sequence, 3);

    let since_first = export_store.audit_stream_since(1);
    assert_eq!(since_first.len(), 2);
    assert!(since_first.iter().all(|record| record.sequence > 1));
}

#[test]
fn compliance_export_creates_and_verifies_signed_audit_snapshots() {
    let mut export_store = ComplianceExportStore::new(
        RetentionControls::new(4, Duration::from_secs(3600)).expect("retention controls"),
        "phase04-signing-key",
    )
    .expect("export store should initialize");

    let now = UNIX_EPOCH + Duration::from_secs(20_000);
    export_store
        .ingest_rbac_events(
            &[RbacAuditEvent {
                action: grip::domain::rbac::AuditAction::BindCustomPolicy,
                principal_id: "carol".to_string(),
                scope: BindingScope::Workspace(
                    WorkspaceId::try_from(3001_u64).expect("workspace id"),
                ),
                detail: "rules=2".to_string(),
            }],
            now,
        )
        .expect("rbac event should ingest");

    let snapshot = export_store
        .create_signed_snapshot(now + Duration::from_secs(10))
        .expect("snapshot should create");
    assert_eq!(snapshot.record_count, 1);
    assert!(export_store.verify_snapshot(&snapshot));

    let mut tampered = snapshot.clone();
    tampered.signature.push('0');
    assert!(
        !export_store.verify_snapshot(&tampered),
        "tampered signature must fail verification"
    );
}

#[test]
fn compliance_export_retention_controls_prune_stale_and_excess_snapshots() {
    let mut export_store = ComplianceExportStore::new(
        RetentionControls::new(2, Duration::from_secs(10)).expect("retention controls"),
        "phase04-signing-key",
    )
    .expect("export store should initialize");

    let start = SystemTime::UNIX_EPOCH + Duration::from_secs(30_000);
    export_store
        .ingest_rbac_events(
            &[RbacAuditEvent {
                action: grip::domain::rbac::AuditAction::BindRoleTemplate,
                principal_id: "dave".to_string(),
                scope: BindingScope::Project(ProjectId::try_from(4001_u64).expect("project id")),
                detail: "role_template=ProjectViewer".to_string(),
            }],
            start,
        )
        .expect("rbac events should ingest");

    export_store
        .create_signed_snapshot(start + Duration::from_secs(1))
        .expect("snapshot 1");
    export_store
        .create_signed_snapshot(start + Duration::from_secs(6))
        .expect("snapshot 2");
    export_store
        .create_signed_snapshot(start + Duration::from_secs(12))
        .expect("snapshot 3");

    let snapshots = export_store.snapshots();
    assert!(
        snapshots.len() <= 2,
        "snapshot count must obey max_snapshot_count"
    );
    assert!(
        snapshots.iter().all(|snapshot| snapshot.created_at_unix_ms
            >= (start + Duration::from_secs(2))
                .duration_since(UNIX_EPOCH)
                .expect("duration")
                .as_millis()),
        "snapshots older than TTL should be pruned"
    );
}

use crate::domain::id::{ProjectId, TokenId, WorkspaceId};
use std::collections::HashMap;
use std::time::{Duration, SystemTime};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TokenScope {
    Workspace(WorkspaceId),
    Project(ProjectId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TokenExpiryPolicy {
    pub max_ttl: Duration,
    pub default_ttl: Duration,
    pub rotation_interval: Duration,
}

impl TokenExpiryPolicy {
    pub fn new(
        max_ttl: Duration,
        default_ttl: Duration,
        rotation_interval: Duration,
    ) -> Result<Self, TokenGovernanceError> {
        if max_ttl.is_zero() || default_ttl.is_zero() || rotation_interval.is_zero() {
            return Err(TokenGovernanceError::InvalidPolicy);
        }
        if default_ttl > max_ttl {
            return Err(TokenGovernanceError::InvalidPolicy);
        }
        Ok(Self {
            max_ttl,
            default_ttl,
            rotation_interval,
        })
    }
}

impl Default for TokenExpiryPolicy {
    fn default() -> Self {
        Self {
            max_ttl: Duration::from_secs(24 * 60 * 60),
            default_ttl: Duration::from_secs(8 * 60 * 60),
            rotation_interval: Duration::from_secs(4 * 60 * 60),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenState {
    Active,
    Rotated { replacement_token_id: TokenId },
    Revoked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenAuditAction {
    Issue,
    Rotate,
    Revoke,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenAuditEvent {
    pub action: TokenAuditAction,
    pub principal_id: String,
    pub scope: TokenScope,
    pub token_id: TokenId,
    pub detail: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScopedToken {
    pub token_id: TokenId,
    pub scope: TokenScope,
    pub issued_at: SystemTime,
    pub expires_at: SystemTime,
    pub next_rotation_at: SystemTime,
    pub state: TokenState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RotationOutcome {
    pub previous_token_id: TokenId,
    pub replacement_token_id: TokenId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum TokenGovernanceError {
    #[error("token policy is invalid")]
    InvalidPolicy,
    #[error("principal id must be non-empty")]
    InvalidPrincipalId,
    #[error("token ttl must be between 1 second and {max_ttl_secs} seconds")]
    InvalidTtl { max_ttl_secs: u64 },
    #[error("system clock arithmetic overflow while calculating token timestamps")]
    ClockOverflow,
    #[error("token `{token_id:?}` is unknown")]
    UnknownToken { token_id: TokenId },
    #[error("token `{token_id:?}` is expired")]
    TokenExpired { token_id: TokenId },
    #[error("token `{token_id:?}` scope does not match requested scope")]
    ScopeMismatch { token_id: TokenId },
    #[error("token `{token_id:?}` has been rotated to `{replacement_token_id:?}`")]
    TokenRotated {
        token_id: TokenId,
        replacement_token_id: TokenId,
    },
    #[error("token `{token_id:?}` has been revoked")]
    TokenRevoked { token_id: TokenId },
}

#[derive(Debug, Clone)]
struct TokenRecord {
    token_id: TokenId,
    principal_id: String,
    scope: TokenScope,
    issued_at: SystemTime,
    expires_at: SystemTime,
    next_rotation_at: SystemTime,
    state: TokenState,
}

#[derive(Debug, Clone)]
pub struct TokenGovernanceStore {
    policy: TokenExpiryPolicy,
    next_token_value: u64,
    records: HashMap<TokenId, TokenRecord>,
    audit_log: Vec<TokenAuditEvent>,
}

impl TokenGovernanceStore {
    pub fn new(policy: TokenExpiryPolicy) -> Result<Self, TokenGovernanceError> {
        let policy = TokenExpiryPolicy::new(
            policy.max_ttl,
            policy.default_ttl,
            policy.rotation_interval,
        )?;
        Ok(Self {
            policy,
            next_token_value: 1,
            records: HashMap::new(),
            audit_log: Vec::new(),
        })
    }

    pub fn issue_scoped_token(
        &mut self,
        principal_id: impl AsRef<str>,
        scope: TokenScope,
        now: SystemTime,
        requested_ttl: Option<Duration>,
    ) -> Result<ScopedToken, TokenGovernanceError> {
        let principal_id = validate_principal_id(principal_id.as_ref())?.to_string();
        let ttl = requested_ttl.unwrap_or(self.policy.default_ttl);
        if ttl.is_zero() || ttl > self.policy.max_ttl {
            return Err(TokenGovernanceError::InvalidTtl {
                max_ttl_secs: self.policy.max_ttl.as_secs(),
            });
        }

        let token_id = next_token_id(&mut self.next_token_value)?;
        let expires_at = now
            .checked_add(ttl)
            .ok_or(TokenGovernanceError::ClockOverflow)?;
        let next_rotation_at = now
            .checked_add(self.policy.rotation_interval.min(ttl))
            .ok_or(TokenGovernanceError::ClockOverflow)?;

        let record = TokenRecord {
            token_id,
            principal_id: principal_id.clone(),
            scope,
            issued_at: now,
            expires_at,
            next_rotation_at,
            state: TokenState::Active,
        };
        self.records.insert(token_id, record.clone());
        self.audit_log.push(TokenAuditEvent {
            action: TokenAuditAction::Issue,
            principal_id,
            scope,
            token_id,
            detail: format!("ttl_secs={}", ttl.as_secs()),
        });

        Ok(record.as_scoped_token())
    }

    pub fn authorize(
        &self,
        token_id: TokenId,
        scope: TokenScope,
        now: SystemTime,
    ) -> Result<ScopedToken, TokenGovernanceError> {
        let record = self
            .records
            .get(&token_id)
            .ok_or(TokenGovernanceError::UnknownToken { token_id })?;

        if record.scope != scope {
            return Err(TokenGovernanceError::ScopeMismatch { token_id });
        }
        if now >= record.expires_at {
            return Err(TokenGovernanceError::TokenExpired { token_id });
        }

        match record.state {
            TokenState::Active => Ok(record.as_scoped_token()),
            TokenState::Rotated {
                replacement_token_id,
            } => Err(TokenGovernanceError::TokenRotated {
                token_id,
                replacement_token_id,
            }),
            TokenState::Revoked => Err(TokenGovernanceError::TokenRevoked { token_id }),
        }
    }

    pub fn rotate_due_tokens(
        &mut self,
        now: SystemTime,
    ) -> Result<Vec<RotationOutcome>, TokenGovernanceError> {
        let due_token_ids: Vec<TokenId> = self
            .records
            .values()
            .filter(|record| matches!(record.state, TokenState::Active))
            .filter(|record| now < record.expires_at)
            .filter(|record| now >= record.next_rotation_at)
            .map(|record| record.token_id)
            .collect();

        let mut outcomes = Vec::new();
        for token_id in due_token_ids {
            let Some(old_record) = self.records.get(&token_id).cloned() else {
                continue;
            };

            let replacement = self.issue_scoped_token(
                old_record.principal_id.clone(),
                old_record.scope,
                now,
                Some(self.policy.default_ttl),
            )?;

            if let Some(record) = self.records.get_mut(&token_id) {
                record.state = TokenState::Rotated {
                    replacement_token_id: replacement.token_id,
                };
            }

            self.audit_log.push(TokenAuditEvent {
                action: TokenAuditAction::Rotate,
                principal_id: old_record.principal_id,
                scope: old_record.scope,
                token_id,
                detail: format!("replacement_token_id={:?}", replacement.token_id),
            });

            outcomes.push(RotationOutcome {
                previous_token_id: token_id,
                replacement_token_id: replacement.token_id,
            });
        }

        Ok(outcomes)
    }

    pub fn revoke(&mut self, token_id: TokenId) -> Result<(), TokenGovernanceError> {
        let record = self
            .records
            .get_mut(&token_id)
            .ok_or(TokenGovernanceError::UnknownToken { token_id })?;
        record.state = TokenState::Revoked;
        self.audit_log.push(TokenAuditEvent {
            action: TokenAuditAction::Revoke,
            principal_id: record.principal_id.clone(),
            scope: record.scope,
            token_id,
            detail: "manual revoke".to_string(),
        });
        Ok(())
    }

    pub fn audit_log(&self) -> &[TokenAuditEvent] {
        &self.audit_log
    }
}

fn validate_principal_id(principal_id: &str) -> Result<&str, TokenGovernanceError> {
    let trimmed = principal_id.trim();
    if trimmed.is_empty() {
        return Err(TokenGovernanceError::InvalidPrincipalId);
    }
    Ok(trimmed)
}

fn next_token_id(next_token_value: &mut u64) -> Result<TokenId, TokenGovernanceError> {
    let token_id = TokenId::try_from(*next_token_value).map_err(|_| TokenGovernanceError::ClockOverflow)?;
    *next_token_value = next_token_value
        .checked_add(1)
        .ok_or(TokenGovernanceError::ClockOverflow)?;
    Ok(token_id)
}

impl TokenRecord {
    fn as_scoped_token(&self) -> ScopedToken {
        ScopedToken {
            token_id: self.token_id,
            scope: self.scope,
            issued_at: self.issued_at,
            expires_at: self.expires_at,
            next_rotation_at: self.next_rotation_at,
            state: self.state,
        }
    }
}

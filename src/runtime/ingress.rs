use crate::runtime::fairness::SessionKey;
use std::collections::HashMap;
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControlPlaneIngressConfig {
    pub max_per_session_queue: usize,
    pub token_burst: u32,
    pub token_refill_per_sec: u32,
}

impl Default for ControlPlaneIngressConfig {
    fn default() -> Self {
        Self {
            max_per_session_queue: 8,
            token_burst: 64,
            token_refill_per_sec: 64,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ControlPlaneIngressError {
    #[error("{field} must be greater than zero")]
    InvalidConfig { field: &'static str },
    #[error("session id must be non-zero (observed {observed})")]
    InvalidSessionId { observed: u64 },
    #[error("control-plane ingress session `{session_id}` exceeded queue quota {capacity}")]
    SessionQueueQuotaExceeded { session_id: u64, capacity: usize },
    #[error("control-plane ingress session `{session_id}` is rate limited")]
    SessionRateLimited { session_id: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IngressPermit {
    session: SessionKey,
}

impl IngressPermit {
    pub fn session(self) -> SessionKey {
        self.session
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IngressSessionState {
    pub available_tokens: u32,
    pub queued_items: usize,
    pub last_refill_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SessionBudget {
    available_tokens: u32,
    queued_items: usize,
    last_refill_ms: u64,
}

#[derive(Debug, Default)]
pub struct ControlPlaneIngressLimiter {
    config: ControlPlaneIngressConfig,
    sessions: HashMap<SessionKey, SessionBudget>,
}

impl ControlPlaneIngressLimiter {
    pub fn new(config: ControlPlaneIngressConfig) -> Result<Self, ControlPlaneIngressError> {
        validate_config(config)?;
        Ok(Self {
            config,
            sessions: HashMap::new(),
        })
    }

    pub fn admit(
        &mut self,
        session_id: u64,
        now_ms: u64,
    ) -> Result<IngressPermit, ControlPlaneIngressError> {
        let session = SessionKey::new(session_id).map_err(|_| {
            ControlPlaneIngressError::InvalidSessionId {
                observed: session_id,
            }
        })?;

        let budget = self.sessions.entry(session).or_insert(SessionBudget {
            available_tokens: self.config.token_burst,
            queued_items: 0,
            last_refill_ms: now_ms,
        });

        refill_tokens(budget, self.config, now_ms);

        if budget.queued_items >= self.config.max_per_session_queue {
            return Err(ControlPlaneIngressError::SessionQueueQuotaExceeded {
                session_id,
                capacity: self.config.max_per_session_queue,
            });
        }
        if budget.available_tokens == 0 {
            return Err(ControlPlaneIngressError::SessionRateLimited { session_id });
        }

        budget.available_tokens = budget.available_tokens.saturating_sub(1);
        budget.queued_items = budget.queued_items.saturating_add(1);
        Ok(IngressPermit { session })
    }

    pub fn complete(&mut self, permit: IngressPermit) {
        if let Some(budget) = self.sessions.get_mut(&permit.session()) {
            budget.queued_items = budget.queued_items.saturating_sub(1);
        }
    }

    pub fn session_state(&self, session_id: u64) -> Option<IngressSessionState> {
        let session = SessionKey::new(session_id).ok()?;
        self.sessions
            .get(&session)
            .copied()
            .map(|budget| IngressSessionState {
                available_tokens: budget.available_tokens,
                queued_items: budget.queued_items,
                last_refill_ms: budget.last_refill_ms,
            })
    }
}

fn validate_config(config: ControlPlaneIngressConfig) -> Result<(), ControlPlaneIngressError> {
    if config.max_per_session_queue == 0 {
        return Err(ControlPlaneIngressError::InvalidConfig {
            field: "max_per_session_queue",
        });
    }
    if config.token_burst == 0 {
        return Err(ControlPlaneIngressError::InvalidConfig {
            field: "token_burst",
        });
    }
    if config.token_refill_per_sec == 0 {
        return Err(ControlPlaneIngressError::InvalidConfig {
            field: "token_refill_per_sec",
        });
    }
    Ok(())
}

fn refill_tokens(budget: &mut SessionBudget, config: ControlPlaneIngressConfig, now_ms: u64) {
    if now_ms <= budget.last_refill_ms {
        return;
    }
    let elapsed_ms = now_ms.saturating_sub(budget.last_refill_ms);
    let refill = elapsed_ms.saturating_mul(u64::from(config.token_refill_per_sec)) / 1_000;
    if refill == 0 {
        return;
    }

    let next = u64::from(budget.available_tokens).saturating_add(refill);
    budget.available_tokens = next.min(u64::from(config.token_burst)) as u32;
    budget.last_refill_ms = now_ms;
}

#[cfg(test)]
mod tests {
    use super::{ControlPlaneIngressConfig, ControlPlaneIngressError, ControlPlaneIngressLimiter};

    #[test]
    fn ingress_limiter_enforces_quota_and_release() {
        let mut limiter = ControlPlaneIngressLimiter::new(ControlPlaneIngressConfig {
            max_per_session_queue: 2,
            token_burst: 10,
            token_refill_per_sec: 10,
        })
        .expect("config should be valid");

        let p1 = limiter.admit(1, 0).expect("first permit");
        let p2 = limiter.admit(1, 0).expect("second permit");
        let err = limiter
            .admit(1, 0)
            .expect_err("third permit must exceed queue quota");
        assert_eq!(
            err,
            ControlPlaneIngressError::SessionQueueQuotaExceeded {
                session_id: 1,
                capacity: 2,
            }
        );

        limiter.complete(p1);
        limiter.complete(p2);
        limiter
            .admit(1, 0)
            .expect("admission should succeed after completion");
    }

    #[test]
    fn ingress_limiter_enforces_token_bucket_refill() {
        let mut limiter = ControlPlaneIngressLimiter::new(ControlPlaneIngressConfig {
            max_per_session_queue: 8,
            token_burst: 2,
            token_refill_per_sec: 2,
        })
        .expect("config should be valid");

        let p1 = limiter.admit(7, 0).expect("first permit");
        let p2 = limiter.admit(7, 0).expect("second permit");
        limiter.complete(p1);
        limiter.complete(p2);

        let err = limiter
            .admit(7, 0)
            .expect_err("third permit should be rate limited");
        assert_eq!(
            err,
            ControlPlaneIngressError::SessionRateLimited { session_id: 7 }
        );

        limiter
            .admit(7, 1_000)
            .expect("token refill should allow admission after 1s");
    }

    #[test]
    fn ingress_limiter_is_session_scoped() {
        let mut limiter = ControlPlaneIngressLimiter::new(ControlPlaneIngressConfig {
            max_per_session_queue: 1,
            token_burst: 1,
            token_refill_per_sec: 1,
        })
        .expect("config should be valid");

        let p1 = limiter.admit(1, 0).expect("session 1 permit");
        let p2 = limiter.admit(2, 0).expect("session 2 permit");

        limiter.complete(p1);
        limiter.complete(p2);

        assert!(limiter.session_state(1).is_some());
        assert!(limiter.session_state(2).is_some());
    }
}

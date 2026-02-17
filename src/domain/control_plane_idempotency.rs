use crate::domain::id::RequestId;
use std::collections::HashMap;
use std::time::{Duration, SystemTime};
use thiserror::Error;

pub const DEFAULT_IDEMPOTENCY_DEDUP_WINDOW: Duration = Duration::from_secs(24 * 60 * 60);
pub const IDEMPOTENCY_PAYLOAD_CONFLICT_STATUS: u16 = 409;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlPlaneResponse {
    pub status_code: u16,
    pub body: String,
}

impl ControlPlaneResponse {
    pub fn new(
        status_code: u16,
        body: impl AsRef<str>,
    ) -> Result<Self, ControlPlaneIdempotencyError> {
        if !(100..=599).contains(&status_code) {
            return Err(ControlPlaneIdempotencyError::InvalidStatusCode { status_code });
        }

        Ok(Self {
            status_code,
            body: body.as_ref().to_string(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdempotencyResolution {
    Executed {
        request_id: RequestId,
        response: ControlPlaneResponse,
    },
    Replayed {
        request_id: RequestId,
        original_request_id: RequestId,
        response: ControlPlaneResponse,
    },
}

impl IdempotencyResolution {
    pub fn response(&self) -> &ControlPlaneResponse {
        match self {
            Self::Executed { response, .. } | Self::Replayed { response, .. } => response,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ControlPlaneIdempotencyError {
    #[error("dedup window must be non-zero")]
    InvalidDedupWindow,
    #[error("idempotency key must be non-empty")]
    InvalidIdempotencyKey,
    #[error("normalized payload must be non-empty")]
    InvalidNormalizedPayload,
    #[error("response status code `{status_code}` must be between 100 and 599")]
    InvalidStatusCode { status_code: u16 },
    #[error("system clock arithmetic overflow while applying dedup window")]
    ClockOverflow,
    #[error(
        "idempotency key `{idempotency_key}` conflicts with existing request `{existing_request_id:?}`"
    )]
    PayloadMismatchConflict {
        idempotency_key: String,
        existing_request_id: RequestId,
        conflict_status: u16,
    },
}

impl ControlPlaneIdempotencyError {
    pub fn http_status_code(&self) -> Option<u16> {
        match self {
            Self::PayloadMismatchConflict {
                conflict_status, ..
            } => Some(*conflict_status),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
struct IdempotencyEntry {
    request_id: RequestId,
    normalized_payload: String,
    response: ControlPlaneResponse,
    expires_at: SystemTime,
}

#[derive(Debug, Clone)]
pub struct ControlPlaneIdempotencyStore {
    dedup_window: Duration,
    entries: HashMap<String, IdempotencyEntry>,
}

impl ControlPlaneIdempotencyStore {
    pub fn new(dedup_window: Duration) -> Result<Self, ControlPlaneIdempotencyError> {
        if dedup_window.is_zero() {
            return Err(ControlPlaneIdempotencyError::InvalidDedupWindow);
        }

        Ok(Self {
            dedup_window,
            entries: HashMap::new(),
        })
    }

    pub fn dedup_window(&self) -> Duration {
        self.dedup_window
    }

    pub fn active_entry_count(&self) -> usize {
        self.entries.len()
    }

    pub fn execute_mutation(
        &mut self,
        request_id: RequestId,
        idempotency_key: impl AsRef<str>,
        normalized_payload: impl AsRef<str>,
        now: SystemTime,
        execute: impl FnOnce() -> ControlPlaneResponse,
    ) -> Result<IdempotencyResolution, ControlPlaneIdempotencyError> {
        if let Some(replayed) = self.replay_or_conflict(
            request_id,
            idempotency_key.as_ref(),
            normalized_payload.as_ref(),
            now,
        )? {
            return Ok(replayed);
        }

        let response = execute();
        self.store_executed(
            request_id,
            idempotency_key,
            normalized_payload,
            now,
            response,
        )
    }

    pub fn replay_or_conflict(
        &mut self,
        request_id: RequestId,
        idempotency_key: impl AsRef<str>,
        normalized_payload: impl AsRef<str>,
        now: SystemTime,
    ) -> Result<Option<IdempotencyResolution>, ControlPlaneIdempotencyError> {
        self.prune_expired(now);

        let key = validate_non_empty(
            idempotency_key.as_ref(),
            ControlPlaneIdempotencyError::InvalidIdempotencyKey,
        )?;
        let payload = validate_non_empty(
            normalized_payload.as_ref(),
            ControlPlaneIdempotencyError::InvalidNormalizedPayload,
        )?;

        let Some(existing) = self.entries.get(key) else {
            return Ok(None);
        };

        if existing.normalized_payload == payload {
            return Ok(Some(IdempotencyResolution::Replayed {
                request_id,
                original_request_id: existing.request_id,
                response: existing.response.clone(),
            }));
        }

        Err(ControlPlaneIdempotencyError::PayloadMismatchConflict {
            idempotency_key: key.to_string(),
            existing_request_id: existing.request_id,
            conflict_status: IDEMPOTENCY_PAYLOAD_CONFLICT_STATUS,
        })
    }

    pub fn store_executed(
        &mut self,
        request_id: RequestId,
        idempotency_key: impl AsRef<str>,
        normalized_payload: impl AsRef<str>,
        now: SystemTime,
        response: ControlPlaneResponse,
    ) -> Result<IdempotencyResolution, ControlPlaneIdempotencyError> {
        self.prune_expired(now);

        let key = validate_non_empty(
            idempotency_key.as_ref(),
            ControlPlaneIdempotencyError::InvalidIdempotencyKey,
        )?;
        let payload = validate_non_empty(
            normalized_payload.as_ref(),
            ControlPlaneIdempotencyError::InvalidNormalizedPayload,
        )?;
        let expires_at = now
            .checked_add(self.dedup_window)
            .ok_or(ControlPlaneIdempotencyError::ClockOverflow)?;

        self.entries.insert(
            key.to_string(),
            IdempotencyEntry {
                request_id,
                normalized_payload: payload.to_string(),
                response: response.clone(),
                expires_at,
            },
        );

        Ok(IdempotencyResolution::Executed {
            request_id,
            response,
        })
    }

    fn prune_expired(&mut self, now: SystemTime) {
        self.entries.retain(|_, entry| now < entry.expires_at);
    }
}

impl Default for ControlPlaneIdempotencyStore {
    fn default() -> Self {
        Self::new(DEFAULT_IDEMPOTENCY_DEDUP_WINDOW)
            .expect("default control-plane idempotency dedup window must be valid")
    }
}

fn validate_non_empty(
    value: &str,
    error: ControlPlaneIdempotencyError,
) -> Result<&str, ControlPlaneIdempotencyError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(error);
    }
    Ok(trimmed)
}

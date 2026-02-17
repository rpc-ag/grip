use crate::runtime::actor::WorkerKind;
use crate::runtime::actor_graph::ActorMailboxCapacities;
use thiserror::Error;

const MIN_BYTES_PER_STREAM: u64 = 1024;
const RESERVED_FD_HEADROOM: u32 = 64;
const ESTIMATED_CONTROL_MSG_BYTES: u64 = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResourceBudgetConfig {
    pub max_sessions: u32,
    pub max_streams_per_session: u16,
    pub memory_budget_bytes: u64,
    pub fd_budget: u32,
    pub queue_memory_fraction_bps: u16,
}

impl Default for ResourceBudgetConfig {
    fn default() -> Self {
        Self {
            max_sessions: 1024,
            max_streams_per_session: 32,
            memory_budget_bytes: 512 * 1024 * 1024,
            fd_budget: 4096,
            queue_memory_fraction_bps: 2000,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ResourceBudgetError {
    #[error("{field} must be greater than zero")]
    ZeroField { field: &'static str },
    #[error("queue_memory_fraction_bps must be in 1..=10000 (observed {value})")]
    InvalidQueueMemoryFraction { value: u16 },
    #[error("max_sessions * max_streams_per_session overflowed while deriving stream budget")]
    StreamBudgetOverflow,
    #[error("max_sessions + reserved fd headroom overflowed while deriving fd budget")]
    FdBudgetOverflow,
    #[error(
        "memory budget is insufficient for stream floor: required={required_bytes} actual={actual_bytes}"
    )]
    InsufficientMemoryBudget {
        required_bytes: u64,
        actual_bytes: u64,
    },
    #[error(
        "fd budget is insufficient for session load: required={required_fds} actual={actual_fds}"
    )]
    InsufficientFdBudget { required_fds: u32, actual_fds: u32 },
    #[error("derived mailbox capacity overflowed usize for actor `{actor}`")]
    CapacityOverflow { actor: WorkerKind },
    #[error("derived mailbox capacity for actor `{actor}` is zero")]
    ZeroDerivedCapacity { actor: WorkerKind },
    #[error("mailbox capacity for actor `{actor}` must be >= 1 (observed {observed})")]
    InvalidMailboxCapacity { actor: WorkerKind, observed: usize },
}

impl ResourceBudgetConfig {
    pub fn validate(self) -> Result<(), ResourceBudgetError> {
        if self.max_sessions == 0 {
            return Err(ResourceBudgetError::ZeroField {
                field: "max_sessions",
            });
        }
        if self.max_streams_per_session == 0 {
            return Err(ResourceBudgetError::ZeroField {
                field: "max_streams_per_session",
            });
        }
        if self.memory_budget_bytes == 0 {
            return Err(ResourceBudgetError::ZeroField {
                field: "memory_budget_bytes",
            });
        }
        if self.fd_budget == 0 {
            return Err(ResourceBudgetError::ZeroField { field: "fd_budget" });
        }
        if self.queue_memory_fraction_bps == 0 || self.queue_memory_fraction_bps > 10_000 {
            return Err(ResourceBudgetError::InvalidQueueMemoryFraction {
                value: self.queue_memory_fraction_bps,
            });
        }

        let stream_budget = u64::from(self.max_sessions)
            .checked_mul(u64::from(self.max_streams_per_session))
            .ok_or(ResourceBudgetError::StreamBudgetOverflow)?;
        let required_bytes = stream_budget
            .checked_mul(MIN_BYTES_PER_STREAM)
            .ok_or(ResourceBudgetError::StreamBudgetOverflow)?;
        if self.memory_budget_bytes < required_bytes {
            return Err(ResourceBudgetError::InsufficientMemoryBudget {
                required_bytes,
                actual_bytes: self.memory_budget_bytes,
            });
        }

        let required_fds = self
            .max_sessions
            .checked_add(RESERVED_FD_HEADROOM)
            .ok_or(ResourceBudgetError::FdBudgetOverflow)?;
        if self.fd_budget < required_fds {
            return Err(ResourceBudgetError::InsufficientFdBudget {
                required_fds,
                actual_fds: self.fd_budget,
            });
        }

        Ok(())
    }

    pub fn derive_actor_mailbox_capacities(
        self,
    ) -> Result<ActorMailboxCapacities, ResourceBudgetError> {
        self.validate()?;

        let queue_budget_bytes = self
            .memory_budget_bytes
            .checked_mul(u64::from(self.queue_memory_fraction_bps))
            .ok_or(ResourceBudgetError::StreamBudgetOverflow)?
            / 10_000;
        let queue_budget_messages = (queue_budget_bytes / ESTIMATED_CONTROL_MSG_BYTES).max(4);

        let conn_supervisor =
            derive_weighted_capacity(WorkerKind::ConnSupervisor, queue_budget_messages, 1, 6)?;
        let stream_registry =
            derive_weighted_capacity(WorkerKind::StreamRegistry, queue_budget_messages, 2, 6)?;
        let persistence_worker =
            derive_weighted_capacity(WorkerKind::PersistenceWorker, queue_budget_messages, 2, 6)?;
        let introspection_worker =
            derive_weighted_capacity(WorkerKind::IntrospectionWorker, queue_budget_messages, 1, 6)?;

        let capacities = ActorMailboxCapacities {
            conn_supervisor,
            stream_registry,
            persistence_worker,
            introspection_worker,
        };
        validate_actor_mailbox_capacities(capacities)?;
        Ok(capacities)
    }
}

pub fn validate_actor_mailbox_capacities(
    capacities: ActorMailboxCapacities,
) -> Result<(), ResourceBudgetError> {
    for (actor, observed) in [
        (WorkerKind::ConnSupervisor, capacities.conn_supervisor),
        (WorkerKind::StreamRegistry, capacities.stream_registry),
        (WorkerKind::PersistenceWorker, capacities.persistence_worker),
        (
            WorkerKind::IntrospectionWorker,
            capacities.introspection_worker,
        ),
    ] {
        if observed == 0 {
            return Err(ResourceBudgetError::InvalidMailboxCapacity { actor, observed });
        }
    }
    Ok(())
}

fn derive_weighted_capacity(
    actor: WorkerKind,
    queue_budget_messages: u64,
    weight: u64,
    weight_sum: u64,
) -> Result<usize, ResourceBudgetError> {
    let weighted = queue_budget_messages
        .checked_mul(weight)
        .ok_or(ResourceBudgetError::StreamBudgetOverflow)?
        / weight_sum;
    let normalized = weighted.max(1);
    let capacity =
        usize::try_from(normalized).map_err(|_| ResourceBudgetError::CapacityOverflow { actor })?;
    if capacity == 0 {
        return Err(ResourceBudgetError::ZeroDerivedCapacity { actor });
    }
    Ok(capacity)
}

#[cfg(test)]
mod tests {
    use super::{validate_actor_mailbox_capacities, ResourceBudgetConfig, ResourceBudgetError};
    use crate::runtime::actor::WorkerKind;
    use crate::runtime::actor_graph::ActorMailboxCapacities;

    #[test]
    fn derive_actor_mailbox_capacities_produces_non_zero_capacities() {
        let capacities = ResourceBudgetConfig::default()
            .derive_actor_mailbox_capacities()
            .expect("default resource budget should derive capacities");
        assert!(capacities.conn_supervisor > 0);
        assert!(capacities.stream_registry > 0);
        assert!(capacities.persistence_worker > 0);
        assert!(capacities.introspection_worker > 0);
    }

    #[test]
    fn validate_actor_mailbox_capacities_rejects_zero_capacity() {
        let err = validate_actor_mailbox_capacities(ActorMailboxCapacities {
            conn_supervisor: 0,
            stream_registry: 1,
            persistence_worker: 1,
            introspection_worker: 1,
        })
        .expect_err("zero actor mailbox capacity must be rejected");
        assert_eq!(
            err,
            ResourceBudgetError::InvalidMailboxCapacity {
                actor: WorkerKind::ConnSupervisor,
                observed: 0,
            }
        );
    }
}

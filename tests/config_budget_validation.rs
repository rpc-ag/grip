use grip::runtime::actor::WorkerKind;
use grip::runtime::actor_graph::ActorMailboxCapacities;
use grip::runtime::budget::{
    validate_actor_mailbox_capacities, ResourceBudgetConfig, ResourceBudgetError,
};

#[test]
fn resource_budget_math_derives_expected_weighted_mailbox_capacities() {
    let config = ResourceBudgetConfig {
        max_sessions: 64,
        max_streams_per_session: 8,
        memory_budget_bytes: 16 * 1024 * 1024,
        fd_budget: 1024,
        queue_memory_fraction_bps: 2500,
    };

    let capacities = config
        .derive_actor_mailbox_capacities()
        .expect("resource budget should derive valid capacities");

    assert_eq!(capacities.conn_supervisor, 2730);
    assert_eq!(capacities.stream_registry, 5461);
    assert_eq!(capacities.persistence_worker, 5461);
    assert_eq!(capacities.introspection_worker, 2730);
}

#[test]
fn config_validation_rejects_insufficient_memory_budget() {
    let err = ResourceBudgetConfig {
        max_sessions: 32,
        max_streams_per_session: 32,
        memory_budget_bytes: 1_000_000,
        fd_budget: 1024,
        queue_memory_fraction_bps: 2000,
    }
    .validate()
    .expect_err("memory budget below stream floor must be rejected");

    assert_eq!(
        err,
        ResourceBudgetError::InsufficientMemoryBudget {
            required_bytes: 1_048_576,
            actual_bytes: 1_000_000,
        }
    );
}

#[test]
fn config_validation_rejects_insufficient_fd_budget() {
    let err = ResourceBudgetConfig {
        max_sessions: 64,
        max_streams_per_session: 8,
        memory_budget_bytes: 16 * 1024 * 1024,
        fd_budget: 100,
        queue_memory_fraction_bps: 2000,
    }
    .validate()
    .expect_err("fd budget below session+headroom floor must be rejected");

    assert_eq!(
        err,
        ResourceBudgetError::InsufficientFdBudget {
            required_fds: 128,
            actual_fds: 100,
        }
    );
}

#[test]
fn mailbox_capacity_validation_rejects_zero_capacity() {
    let err = validate_actor_mailbox_capacities(ActorMailboxCapacities {
        conn_supervisor: 0,
        stream_registry: 1,
        persistence_worker: 1,
        introspection_worker: 1,
    })
    .expect_err("zero mailbox capacity must be rejected");

    assert_eq!(
        err,
        ResourceBudgetError::InvalidMailboxCapacity {
            actor: WorkerKind::ConnSupervisor,
            observed: 0,
        }
    );
}

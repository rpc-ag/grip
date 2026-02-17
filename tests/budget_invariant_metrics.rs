use grip::runtime::budget::ResourceBudgetConfig;
use grip::runtime::budget_invariants::{
    assert_budget_invariants, evaluate_budget_invariants, BudgetInvariant, BudgetInvariantError,
    BudgetInvariantLevel, BudgetInvariantLimits, BudgetInvariantObserved,
};

#[test]
fn limits_derive_from_resource_budget_contract() {
    let limits = BudgetInvariantLimits::from_resource_budget(ResourceBudgetConfig::default())
        .expect("default budget should be valid");
    assert_eq!(limits.max_sessions, 1024);
    assert_eq!(limits.max_streams, 1024 * 32);
    assert_eq!(limits.memory_budget_bytes, 512 * 1024 * 1024);
    assert_eq!(limits.fd_budget, 4096);
}

#[test]
fn invariants_emit_metric_mapped_utilization_signals() {
    let signals = evaluate_budget_invariants(
        BudgetInvariantLimits {
            max_sessions: 100,
            max_streams: 200,
            memory_budget_bytes: 10_000,
            fd_budget: 400,
        },
        BudgetInvariantObserved {
            sessions: 50,
            streams: 180,
            memory_bytes: 7_500,
            fd_count: 300,
        },
    );

    assert_eq!(
        signals[0].invariant.metric_name(),
        "grip_runtime_budget_sessions_utilization_bps"
    );
    assert_eq!(
        signals[1].invariant.metric_name(),
        "grip_runtime_budget_streams_utilization_bps"
    );
    assert_eq!(
        signals[2].invariant.metric_name(),
        "grip_runtime_budget_memory_utilization_bps"
    );
    assert_eq!(
        signals[3].invariant.metric_name(),
        "grip_runtime_budget_fd_utilization_bps"
    );

    for signal in signals {
        assert_eq!(signal.level, BudgetInvariantLevel::WithinLimit);
        assert!(signal.utilization_bps <= 10_000);
    }
}

#[test]
fn invariant_assertion_returns_deterministic_exceeded_error() {
    let err = assert_budget_invariants(
        BudgetInvariantLimits {
            max_sessions: 10,
            max_streams: 100,
            memory_budget_bytes: 1_000,
            fd_budget: 100,
        },
        BudgetInvariantObserved {
            sessions: 11,
            streams: 50,
            memory_bytes: 900,
            fd_count: 20,
        },
    )
    .expect_err("session cap breach should fail deterministically");

    assert_eq!(
        err,
        BudgetInvariantError::Exceeded {
            invariant: BudgetInvariant::Sessions,
            observed: 11,
            limit: 10,
        }
    );
}

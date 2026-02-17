use grip::runtime::supervision::{
    decide_supervision_action, SupervisionDecision, SupervisionError, SupervisionStrategy,
};
use std::time::Duration;

#[test]
fn fatal_strategy_chooses_stop_runtime() {
    let decision = decide_supervision_action(SupervisionStrategy::Fatal, 1)
        .expect("fatal strategy should be valid");
    assert_eq!(decision, SupervisionDecision::StopRuntimeFatal);
}

#[test]
fn restart_strategy_applies_exponential_backoff_then_escalates() {
    let strategy = SupervisionStrategy::RestartWithBackoff {
        base_delay: Duration::from_millis(100),
        max_delay: Duration::from_millis(800),
        max_restarts: 3,
    };

    let first = decide_supervision_action(strategy, 1).expect("attempt 1 decision");
    let second = decide_supervision_action(strategy, 2).expect("attempt 2 decision");
    let third = decide_supervision_action(strategy, 3).expect("attempt 3 decision");
    let fourth = decide_supervision_action(strategy, 4).expect("attempt 4 decision");

    assert_eq!(
        first,
        SupervisionDecision::RestartAfter {
            attempt: 1,
            delay: Duration::from_millis(100),
        }
    );
    assert_eq!(
        second,
        SupervisionDecision::RestartAfter {
            attempt: 2,
            delay: Duration::from_millis(200),
        }
    );
    assert_eq!(
        third,
        SupervisionDecision::RestartAfter {
            attempt: 3,
            delay: Duration::from_millis(400),
        }
    );
    assert_eq!(fourth, SupervisionDecision::Escalate { attempt: 4 });
}

#[test]
fn escalate_strategy_always_escalates() {
    let decision = decide_supervision_action(SupervisionStrategy::Escalate, 2)
        .expect("escalate strategy should be valid");
    assert_eq!(decision, SupervisionDecision::Escalate { attempt: 2 });
}

#[test]
fn supervision_rejects_invalid_failure_count() {
    let err = decide_supervision_action(SupervisionStrategy::Fatal, 0)
        .expect_err("zero failure count must be rejected");
    assert_eq!(err, SupervisionError::InvalidFailureCount { observed: 0 });
}

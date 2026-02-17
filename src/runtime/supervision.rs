use crate::runtime::actor::WorkerKind;
use std::time::Duration;
use thiserror::Error;

const MAX_BACKOFF_SHIFT: u32 = 31;
const STREAM_REGISTRY_BASE_DELAY_MS: u64 = 50;
const STREAM_REGISTRY_MAX_DELAY_MS: u64 = 500;
const STREAM_REGISTRY_MAX_RESTARTS: u32 = 4;
const PERSISTENCE_BASE_DELAY_MS: u64 = 100;
const PERSISTENCE_MAX_DELAY_MS: u64 = 1_000;
const PERSISTENCE_MAX_RESTARTS: u32 = 5;
const INTROSPECTION_BASE_DELAY_MS: u64 = 25;
const INTROSPECTION_MAX_DELAY_MS: u64 = 250;
const INTROSPECTION_MAX_RESTARTS: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SupervisionStrategy {
    Fatal,
    RestartWithBackoff {
        base_delay: Duration,
        max_delay: Duration,
        max_restarts: u32,
    },
    Escalate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SupervisionDecision {
    StopRuntimeFatal,
    RestartAfter { attempt: u32, delay: Duration },
    Escalate { attempt: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SupervisionError {
    #[error("consecutive_failures must be >= 1 (observed {observed})")]
    InvalidFailureCount { observed: u32 },
    #[error("restart strategy base_delay must be greater than zero")]
    ZeroBaseDelay,
    #[error("restart strategy max_delay must be greater than zero")]
    ZeroMaxDelay,
    #[error("restart strategy max_restarts must be greater than zero")]
    ZeroMaxRestarts,
    #[error("restart strategy max_delay must be >= base_delay")]
    MaxDelayLessThanBaseDelay,
}

pub fn strategy_for_worker(worker: WorkerKind) -> SupervisionStrategy {
    match worker {
        WorkerKind::ConnSupervisor => SupervisionStrategy::Escalate,
        WorkerKind::StreamRegistry => SupervisionStrategy::RestartWithBackoff {
            base_delay: Duration::from_millis(STREAM_REGISTRY_BASE_DELAY_MS),
            max_delay: Duration::from_millis(STREAM_REGISTRY_MAX_DELAY_MS),
            max_restarts: STREAM_REGISTRY_MAX_RESTARTS,
        },
        WorkerKind::PersistenceWorker => SupervisionStrategy::RestartWithBackoff {
            base_delay: Duration::from_millis(PERSISTENCE_BASE_DELAY_MS),
            max_delay: Duration::from_millis(PERSISTENCE_MAX_DELAY_MS),
            max_restarts: PERSISTENCE_MAX_RESTARTS,
        },
        WorkerKind::IntrospectionWorker => SupervisionStrategy::RestartWithBackoff {
            base_delay: Duration::from_millis(INTROSPECTION_BASE_DELAY_MS),
            max_delay: Duration::from_millis(INTROSPECTION_MAX_DELAY_MS),
            max_restarts: INTROSPECTION_MAX_RESTARTS,
        },
    }
}

pub fn decision_for_worker_failure(
    worker: WorkerKind,
    consecutive_failures: u32,
) -> Result<SupervisionDecision, SupervisionError> {
    decide_supervision_action(strategy_for_worker(worker), consecutive_failures)
}

pub fn decide_supervision_action(
    strategy: SupervisionStrategy,
    consecutive_failures: u32,
) -> Result<SupervisionDecision, SupervisionError> {
    if consecutive_failures == 0 {
        return Err(SupervisionError::InvalidFailureCount { observed: 0 });
    }

    match strategy {
        SupervisionStrategy::Fatal => Ok(SupervisionDecision::StopRuntimeFatal),
        SupervisionStrategy::Escalate => Ok(SupervisionDecision::Escalate {
            attempt: consecutive_failures,
        }),
        SupervisionStrategy::RestartWithBackoff {
            base_delay,
            max_delay,
            max_restarts,
        } => {
            validate_restart_policy(base_delay, max_delay, max_restarts)?;

            if consecutive_failures > max_restarts {
                return Ok(SupervisionDecision::Escalate {
                    attempt: consecutive_failures,
                });
            }

            let delay = exponential_backoff_delay(base_delay, max_delay, consecutive_failures);
            Ok(SupervisionDecision::RestartAfter {
                attempt: consecutive_failures,
                delay,
            })
        }
    }
}

fn validate_restart_policy(
    base_delay: Duration,
    max_delay: Duration,
    max_restarts: u32,
) -> Result<(), SupervisionError> {
    if base_delay.is_zero() {
        return Err(SupervisionError::ZeroBaseDelay);
    }
    if max_delay.is_zero() {
        return Err(SupervisionError::ZeroMaxDelay);
    }
    if max_restarts == 0 {
        return Err(SupervisionError::ZeroMaxRestarts);
    }
    if max_delay < base_delay {
        return Err(SupervisionError::MaxDelayLessThanBaseDelay);
    }
    Ok(())
}

fn exponential_backoff_delay(base_delay: Duration, max_delay: Duration, attempt: u32) -> Duration {
    let shift = attempt.saturating_sub(1).min(MAX_BACKOFF_SHIFT);
    let multiplier = 1_u32 << shift;
    let delay = base_delay.saturating_mul(multiplier);
    delay.min(max_delay)
}

#[cfg(test)]
mod tests {
    use super::{
        decide_supervision_action, decision_for_worker_failure, strategy_for_worker,
        SupervisionDecision, SupervisionError, SupervisionStrategy,
    };
    use crate::runtime::actor::WorkerKind;
    use std::time::Duration;

    #[test]
    fn fatal_strategy_stops_runtime() {
        let decision = decide_supervision_action(SupervisionStrategy::Fatal, 1)
            .expect("fatal strategy should always map to stop");
        assert_eq!(decision, SupervisionDecision::StopRuntimeFatal);
    }

    #[test]
    fn restart_strategy_uses_exponential_backoff_until_max_restarts() {
        let strategy = SupervisionStrategy::RestartWithBackoff {
            base_delay: Duration::from_millis(50),
            max_delay: Duration::from_millis(500),
            max_restarts: 4,
        };

        let first = decide_supervision_action(strategy, 1).expect("first restart decision");
        let fourth = decide_supervision_action(strategy, 4).expect("fourth restart decision");
        let fifth = decide_supervision_action(strategy, 5).expect("fifth decision");

        assert_eq!(
            first,
            SupervisionDecision::RestartAfter {
                attempt: 1,
                delay: Duration::from_millis(50),
            }
        );
        assert_eq!(
            fourth,
            SupervisionDecision::RestartAfter {
                attempt: 4,
                delay: Duration::from_millis(400),
            }
        );
        assert_eq!(fifth, SupervisionDecision::Escalate { attempt: 5 });
    }

    #[test]
    fn restart_strategy_rejects_invalid_policy() {
        let strategy = SupervisionStrategy::RestartWithBackoff {
            base_delay: Duration::from_millis(0),
            max_delay: Duration::from_millis(500),
            max_restarts: 4,
        };
        let err = decide_supervision_action(strategy, 1).expect_err("zero base delay must fail");
        assert_eq!(err, SupervisionError::ZeroBaseDelay);
    }

    #[test]
    fn worker_supervision_strategy_mapping_matches_phase01_policy() {
        assert_eq!(
            strategy_for_worker(WorkerKind::ConnSupervisor),
            SupervisionStrategy::Escalate
        );
        assert!(matches!(
            strategy_for_worker(WorkerKind::StreamRegistry),
            SupervisionStrategy::RestartWithBackoff { .. }
        ));
        assert!(matches!(
            strategy_for_worker(WorkerKind::PersistenceWorker),
            SupervisionStrategy::RestartWithBackoff { .. }
        ));
        assert!(matches!(
            strategy_for_worker(WorkerKind::IntrospectionWorker),
            SupervisionStrategy::RestartWithBackoff { .. }
        ));
    }

    #[test]
    fn worker_failure_decision_uses_worker_strategy() {
        let conn = decision_for_worker_failure(WorkerKind::ConnSupervisor, 1)
            .expect("conn supervision decision should resolve");
        assert_eq!(conn, SupervisionDecision::Escalate { attempt: 1 });

        let stream = decision_for_worker_failure(WorkerKind::StreamRegistry, 1)
            .expect("stream supervision decision should resolve");
        assert!(matches!(
            stream,
            SupervisionDecision::RestartAfter { attempt: 1, .. }
        ));
    }
}

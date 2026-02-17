use crate::metrics::runtime_metrics;
use std::time::Duration;

pub const BASE_RETRY_DELAY: Duration = Duration::from_millis(250);
pub const MAX_RETRY_DELAY: Duration = Duration::from_secs(30);
pub const TERMINAL_FAILURE_COUNT: u32 = 12;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReconnectPolicy {
    pub base_retry_delay: Duration,
    pub max_retry_delay: Duration,
    pub max_attempts: u32,
}

impl Default for ReconnectPolicy {
    fn default() -> Self {
        Self {
            base_retry_delay: BASE_RETRY_DELAY,
            max_retry_delay: MAX_RETRY_DELAY,
            max_attempts: TERMINAL_FAILURE_COUNT,
        }
    }
}

impl ReconnectPolicy {
    pub fn normalized(self) -> Self {
        let base_retry_delay = self.base_retry_delay.max(Duration::from_millis(1));
        let max_retry_delay = self.max_retry_delay.max(base_retry_delay);
        let max_attempts = self.max_attempts.max(1);

        Self {
            base_retry_delay,
            max_retry_delay,
            max_attempts,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetryStatus {
    pub attempt: u32,
    pub next_delay: Duration,
    pub last_failure_reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NeedsAttentionStatus {
    pub failure_count: u32,
    pub last_failure_reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReconnectState {
    Retrying(RetryStatus),
    NeedsAttention(NeedsAttentionStatus),
}

pub trait JitterGenerator {
    fn next_factor(&mut self) -> f64;
}

#[derive(Debug, Clone)]
pub struct LcgJitter {
    state: u64,
}

impl LcgJitter {
    pub fn seeded(seed: u64) -> Self {
        let state = if seed == 0 {
            0x9e37_79b9_7f4a_7c15
        } else {
            seed
        };
        Self { state }
    }
}

impl JitterGenerator for LcgJitter {
    fn next_factor(&mut self) -> f64 {
        // Deterministic [0.5, 1.5] jitter factor for retry delay spreading.
        self.state = self.state.wrapping_mul(6364136223846793005).wrapping_add(1);
        let ratio = (self.state >> 11) as f64 / ((1u64 << 53) as f64);
        0.5 + ratio
    }
}

#[derive(Debug, Clone)]
pub struct ReconnectTracker<J = LcgJitter> {
    consecutive_failures: u32,
    policy: ReconnectPolicy,
    jitter: J,
}

impl ReconnectTracker<LcgJitter> {
    pub fn new(seed: u64) -> Self {
        Self::with_jitter(LcgJitter::seeded(seed))
    }
}

impl<J: JitterGenerator> ReconnectTracker<J> {
    pub fn with_jitter(jitter: J) -> Self {
        Self::with_policy(ReconnectPolicy::default(), jitter)
    }

    pub fn with_policy(policy: ReconnectPolicy, jitter: J) -> Self {
        Self {
            consecutive_failures: 0,
            policy: policy.normalized(),
            jitter,
        }
    }

    pub fn consecutive_failures(&self) -> u32 {
        self.consecutive_failures
    }

    pub fn policy(&self) -> &ReconnectPolicy {
        &self.policy
    }

    pub fn on_success(&mut self) {
        self.consecutive_failures = 0;
    }

    pub fn on_failure(&mut self, reason: impl Into<String>) -> ReconnectState {
        let reason = reason.into();

        if self.consecutive_failures >= self.policy.max_attempts {
            runtime_metrics().inc_reconnect_needs_attention_total();
            return ReconnectState::NeedsAttention(NeedsAttentionStatus {
                failure_count: self.policy.max_attempts,
                last_failure_reason: reason,
            });
        }

        self.consecutive_failures += 1;
        if self.consecutive_failures >= self.policy.max_attempts {
            runtime_metrics().inc_reconnect_needs_attention_total();
            return ReconnectState::NeedsAttention(NeedsAttentionStatus {
                failure_count: self.policy.max_attempts,
                last_failure_reason: reason,
            });
        }

        runtime_metrics().inc_reconnect_retry_total();
        let next_delay = backoff_delay_with_policy(
            self.consecutive_failures,
            self.jitter.next_factor(),
            &self.policy,
        );
        ReconnectState::Retrying(RetryStatus {
            attempt: self.consecutive_failures,
            next_delay,
            last_failure_reason: reason,
        })
    }
}

pub fn backoff_delay_with_jitter(attempt: u32, jitter_factor: f64) -> Duration {
    backoff_delay_with_policy(attempt, jitter_factor, &ReconnectPolicy::default())
}

pub fn backoff_delay_with_policy(
    attempt: u32,
    jitter_factor: f64,
    policy: &ReconnectPolicy,
) -> Duration {
    let capped_attempt = attempt.saturating_sub(1).min(31);
    let scaled = policy.base_retry_delay.as_millis() << capped_attempt;
    let base = scaled.min(policy.max_retry_delay.as_millis()) as f64;

    let factor = jitter_factor.clamp(0.5, 1.5);
    let jittered = (base * factor).round() as u128;
    let capped = jittered.min(policy.max_retry_delay.as_millis());
    Duration::from_millis(capped as u64)
}

#[cfg(test)]
mod tests {
    use super::{
        backoff_delay_with_jitter, JitterGenerator, ReconnectPolicy, ReconnectState,
        ReconnectTracker,
    };
    use std::time::Duration;

    #[derive(Debug, Clone)]
    struct FixedJitter {
        factor: f64,
    }

    impl JitterGenerator for FixedJitter {
        fn next_factor(&mut self) -> f64 {
            self.factor
        }
    }

    #[derive(Debug, Clone)]
    struct SequenceJitter {
        factors: Vec<f64>,
        index: usize,
    }

    impl SequenceJitter {
        fn new(factors: &[f64]) -> Self {
            Self {
                factors: factors.to_vec(),
                index: 0,
            }
        }
    }

    impl JitterGenerator for SequenceJitter {
        fn next_factor(&mut self) -> f64 {
            let factor = self
                .factors
                .get(self.index)
                .copied()
                .unwrap_or(*self.factors.last().unwrap_or(&1.0));
            self.index += 1;
            factor
        }
    }

    #[test]
    fn on_success_resets_failure_counter() {
        let mut tracker = ReconnectTracker::with_jitter(FixedJitter { factor: 1.0 });

        let first = tracker.on_failure("network");
        assert!(matches!(first, ReconnectState::Retrying(_)));
        assert_eq!(tracker.consecutive_failures(), 1);

        tracker.on_success();
        assert_eq!(tracker.consecutive_failures(), 0);
    }

    #[test]
    fn backoff_function_applies_base_and_cap() {
        assert_eq!(
            backoff_delay_with_jitter(1, 1.0),
            Duration::from_millis(250)
        );
        assert_eq!(backoff_delay_with_jitter(20, 1.0), Duration::from_secs(30));
        assert_eq!(backoff_delay_with_jitter(20, 1.5), Duration::from_secs(30));
    }

    #[test]
    fn deterministic_backoff_sequence_uses_exponential_growth_with_jitter() {
        let mut tracker =
            ReconnectTracker::with_jitter(SequenceJitter::new(&[1.0, 1.5, 0.5, 1.25]));
        let expected = [
            Duration::from_millis(250),
            Duration::from_millis(750),
            Duration::from_millis(500),
            Duration::from_millis(2500),
        ];

        for (attempt, expected_delay) in expected.into_iter().enumerate() {
            let state = tracker.on_failure(format!("failure-{attempt}"));
            match state {
                ReconnectState::Retrying(retry) => {
                    assert_eq!(retry.attempt, (attempt as u32) + 1);
                    assert_eq!(retry.next_delay, expected_delay);
                }
                other => panic!("expected retrying state, got {other:?}"),
            }
        }
    }

    #[test]
    fn reaches_terminal_state_at_configured_max_attempts() {
        let policy = ReconnectPolicy {
            base_retry_delay: Duration::from_millis(100),
            max_retry_delay: Duration::from_secs(1),
            max_attempts: 3,
        };
        let mut tracker = ReconnectTracker::with_policy(policy, FixedJitter { factor: 1.0 });

        for attempt in 1..3 {
            let state = tracker.on_failure(format!("attempt-{attempt}"));
            assert!(matches!(state, ReconnectState::Retrying(_)));
        }

        let terminal = tracker.on_failure("attempt-3");
        match terminal {
            ReconnectState::NeedsAttention(status) => {
                assert_eq!(status.failure_count, 3);
                assert_eq!(status.last_failure_reason, "attempt-3");
            }
            other => panic!("expected terminal needs-attention state, got {other:?}"),
        }

        let still_terminal = tracker.on_failure("attempt-4");
        match still_terminal {
            ReconnectState::NeedsAttention(status) => {
                assert_eq!(status.failure_count, 3);
                assert_eq!(status.last_failure_reason, "attempt-4");
            }
            other => panic!("expected terminal needs-attention state, got {other:?}"),
        }
    }

    #[test]
    fn normalizes_invalid_policy_values() {
        let mut tracker = ReconnectTracker::with_policy(
            ReconnectPolicy {
                base_retry_delay: Duration::ZERO,
                max_retry_delay: Duration::ZERO,
                max_attempts: 0,
            },
            FixedJitter { factor: 1.0 },
        );

        assert_eq!(tracker.policy().max_attempts, 1);
        assert_eq!(tracker.policy().base_retry_delay, Duration::from_millis(1));
        assert_eq!(tracker.policy().max_retry_delay, Duration::from_millis(1));

        assert!(matches!(
            tracker.on_failure("first"),
            ReconnectState::NeedsAttention(_)
        ));
    }
}

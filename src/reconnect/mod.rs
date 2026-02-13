use std::time::Duration;

pub const BASE_RETRY_DELAY: Duration = Duration::from_millis(250);
pub const MAX_RETRY_DELAY: Duration = Duration::from_secs(30);
pub const TERMINAL_FAILURE_COUNT: u32 = 12;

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
    jitter: J,
}

impl ReconnectTracker<LcgJitter> {
    pub fn new(seed: u64) -> Self {
        Self::with_jitter(LcgJitter::seeded(seed))
    }
}

impl<J: JitterGenerator> ReconnectTracker<J> {
    pub fn with_jitter(jitter: J) -> Self {
        Self {
            consecutive_failures: 0,
            jitter,
        }
    }

    pub fn consecutive_failures(&self) -> u32 {
        self.consecutive_failures
    }

    pub fn on_success(&mut self) {
        self.consecutive_failures = 0;
    }

    pub fn on_failure(&mut self, reason: impl Into<String>) -> ReconnectState {
        let reason = reason.into();

        if self.consecutive_failures >= TERMINAL_FAILURE_COUNT {
            return ReconnectState::NeedsAttention(NeedsAttentionStatus {
                failure_count: TERMINAL_FAILURE_COUNT,
                last_failure_reason: reason,
            });
        }

        self.consecutive_failures += 1;
        if self.consecutive_failures >= TERMINAL_FAILURE_COUNT {
            return ReconnectState::NeedsAttention(NeedsAttentionStatus {
                failure_count: TERMINAL_FAILURE_COUNT,
                last_failure_reason: reason,
            });
        }

        let next_delay =
            backoff_delay_with_jitter(self.consecutive_failures, self.jitter.next_factor());
        ReconnectState::Retrying(RetryStatus {
            attempt: self.consecutive_failures,
            next_delay,
            last_failure_reason: reason,
        })
    }
}

pub fn backoff_delay_with_jitter(attempt: u32, jitter_factor: f64) -> Duration {
    let capped_attempt = attempt.saturating_sub(1).min(31);
    let scaled = (BASE_RETRY_DELAY.as_millis() as u128) << capped_attempt;
    let base = scaled.min(MAX_RETRY_DELAY.as_millis() as u128) as f64;

    let factor = jitter_factor.clamp(0.5, 1.5);
    let jittered = (base * factor).round() as u128;
    let capped = jittered.min(MAX_RETRY_DELAY.as_millis() as u128);
    Duration::from_millis(capped as u64)
}

#[cfg(test)]
mod tests {
    use super::{backoff_delay_with_jitter, JitterGenerator, ReconnectState, ReconnectTracker};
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
}

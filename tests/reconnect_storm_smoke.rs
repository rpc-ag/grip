use grip::reconnect::{
    backoff_delay_with_jitter, JitterGenerator, ReconnectState, ReconnectTracker, BASE_RETRY_DELAY,
    MAX_RETRY_DELAY, TERMINAL_FAILURE_COUNT,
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

#[test]
fn reconnect_storm_smoke_asserts_base_cap_and_terminal_needs_attention() {
    let mut tracker = ReconnectTracker::with_jitter(FixedJitter { factor: 1.0 });

    let mut last_delay = Duration::ZERO;
    for attempt in 1..TERMINAL_FAILURE_COUNT {
        let state = tracker.on_failure(format!("connect timeout #{attempt}"));
        let retry = match state {
            ReconnectState::Retrying(retry) => retry,
            other => panic!("expected retrying state before terminal threshold, got {other:?}"),
        };

        assert_eq!(retry.attempt, attempt);
        assert_eq!(
            retry.last_failure_reason,
            format!("connect timeout #{attempt}")
        );
        assert!(retry.next_delay >= BASE_RETRY_DELAY);
        assert!(retry.next_delay <= MAX_RETRY_DELAY);
        assert!(retry.next_delay >= last_delay);
        last_delay = retry.next_delay;
    }

    assert_eq!(backoff_delay_with_jitter(1, 1.0), BASE_RETRY_DELAY);
    assert_eq!(backoff_delay_with_jitter(20, 1.0), MAX_RETRY_DELAY);

    let terminal = tracker.on_failure("connect timeout #12");
    match terminal {
        ReconnectState::NeedsAttention(status) => {
            assert_eq!(status.failure_count, TERMINAL_FAILURE_COUNT);
            assert_eq!(status.last_failure_reason, "connect timeout #12");
        }
        other => panic!("expected terminal needs-attention state, got {other:?}"),
    }
}

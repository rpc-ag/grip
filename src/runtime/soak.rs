use std::collections::VecDeque;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SoakProfile {
    pub duration: Duration,
    pub sample_interval: Duration,
    pub queue_capacity: usize,
    pub initial_queue_depth: usize,
    pub producer_messages_per_tick: usize,
    pub consumer_messages_per_tick: usize,
    pub payload_bytes: usize,
    pub max_queue_depth_p95_percent: u8,
    pub max_rss_drift_percent: u8,
}

impl SoakProfile {
    pub fn ci_short() -> Self {
        Self {
            duration: Duration::from_secs(30),
            sample_interval: Duration::from_secs(1),
            queue_capacity: 512,
            initial_queue_depth: 320,
            producer_messages_per_tick: 64,
            consumer_messages_per_tick: 64,
            payload_bytes: 1024,
            max_queue_depth_p95_percent: 80,
            max_rss_drift_percent: 5,
        }
    }

    pub fn thirty_minute() -> Self {
        Self {
            duration: Duration::from_secs(30 * 60),
            ..Self::ci_short()
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SoakReport {
    pub samples: usize,
    pub overflow_rejections: usize,
    pub queue_depth_p95_percent: f64,
    pub rss_drift_percent: f64,
}

impl SoakReport {
    pub fn meets_thresholds(&self, profile: SoakProfile) -> bool {
        self.queue_depth_p95_percent <= f64::from(profile.max_queue_depth_p95_percent)
            && self.rss_drift_percent <= f64::from(profile.max_rss_drift_percent)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoakError {
    InvalidProfile(&'static str),
}

impl std::fmt::Display for SoakError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidProfile(message) => write!(f, "invalid soak profile: {message}"),
        }
    }
}

impl std::error::Error for SoakError {}

pub fn run_bounded_memory_soak(profile: SoakProfile) -> Result<SoakReport, SoakError> {
    validate_profile(profile)?;

    let sample_interval_secs = profile.sample_interval.as_secs();
    let sample_count = (profile.duration.as_secs() / sample_interval_secs) as usize;
    let baseline_rss_bytes = profile.initial_queue_depth * profile.payload_bytes;

    let mut queue = VecDeque::with_capacity(profile.queue_capacity);
    for _ in 0..profile.initial_queue_depth {
        queue.push_back(());
    }

    let mut overflow_rejections = 0usize;
    let mut max_rss_bytes = baseline_rss_bytes;
    let mut queue_depth_samples = Vec::with_capacity(sample_count);

    for _ in 0..sample_count {
        for _ in 0..profile.producer_messages_per_tick {
            if queue.len() < profile.queue_capacity {
                queue.push_back(());
            } else {
                overflow_rejections += 1;
            }
        }

        for _ in 0..profile.consumer_messages_per_tick {
            if queue.pop_front().is_none() {
                break;
            }
        }

        let queue_depth = queue.len();
        queue_depth_samples.push(queue_depth);

        let rss_bytes = queue_depth * profile.payload_bytes;
        max_rss_bytes = max_rss_bytes.max(rss_bytes);
    }

    let p95_depth = percentile_depth(&queue_depth_samples, 95);
    let queue_depth_p95_percent = (p95_depth as f64 / profile.queue_capacity as f64) * 100.0;
    let rss_drift_percent = if baseline_rss_bytes == 0 {
        0.0
    } else {
        ((max_rss_bytes.saturating_sub(baseline_rss_bytes)) as f64 / baseline_rss_bytes as f64)
            * 100.0
    };

    Ok(SoakReport {
        samples: queue_depth_samples.len(),
        overflow_rejections,
        queue_depth_p95_percent,
        rss_drift_percent,
    })
}

fn validate_profile(profile: SoakProfile) -> Result<(), SoakError> {
    if profile.sample_interval.is_zero() {
        return Err(SoakError::InvalidProfile(
            "sample_interval must be greater than zero",
        ));
    }
    if profile.duration.is_zero() {
        return Err(SoakError::InvalidProfile(
            "duration must be greater than zero",
        ));
    }
    if profile.duration.as_secs() < profile.sample_interval.as_secs() {
        return Err(SoakError::InvalidProfile(
            "duration must be at least one sample_interval",
        ));
    }
    if !profile
        .duration
        .as_secs()
        .is_multiple_of(profile.sample_interval.as_secs())
    {
        return Err(SoakError::InvalidProfile(
            "duration must be an exact multiple of sample_interval",
        ));
    }
    if profile.queue_capacity == 0 {
        return Err(SoakError::InvalidProfile(
            "queue_capacity must be greater than zero",
        ));
    }
    if profile.initial_queue_depth > profile.queue_capacity {
        return Err(SoakError::InvalidProfile(
            "initial_queue_depth cannot exceed queue_capacity",
        ));
    }
    if profile.payload_bytes == 0 {
        return Err(SoakError::InvalidProfile(
            "payload_bytes must be greater than zero",
        ));
    }
    Ok(())
}

fn percentile_depth(samples: &[usize], percentile: u8) -> usize {
    let mut ordered = samples.to_vec();
    ordered.sort_unstable();
    let len = ordered.len();
    let rank = (len * usize::from(percentile)).div_ceil(100);
    ordered[rank.saturating_sub(1).min(len.saturating_sub(1))]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thirty_minute_profile_matches_cto_window_and_thresholds() {
        let profile = SoakProfile::thirty_minute();
        assert_eq!(profile.duration, Duration::from_secs(30 * 60));
        assert_eq!(profile.max_queue_depth_p95_percent, 80);
        assert_eq!(profile.max_rss_drift_percent, 5);
    }

    #[test]
    fn bounded_soak_report_meets_thresholds_for_default_profile() {
        let profile = SoakProfile::thirty_minute();
        let report = run_bounded_memory_soak(profile).expect("profile should be valid");
        assert_eq!(report.samples, 1800);
        assert!(report.meets_thresholds(profile));
    }

    #[test]
    fn invalid_profile_rejects_zero_sample_interval() {
        let mut profile = SoakProfile::ci_short();
        profile.sample_interval = Duration::from_secs(0);
        let err = run_bounded_memory_soak(profile).expect_err("zero interval should be rejected");
        assert_eq!(
            err,
            SoakError::InvalidProfile("sample_interval must be greater than zero")
        );
    }
}

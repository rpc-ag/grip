use grip::runtime::soak::{run_bounded_memory_soak, SoakProfile};
use std::time::Duration;

#[test]
fn ci_short_soak_profile_is_fast_and_within_bounds() {
    let profile = SoakProfile::ci_short();
    let report = run_bounded_memory_soak(profile).expect("CI short profile should be valid");

    assert_eq!(profile.duration, Duration::from_secs(30));
    assert_eq!(report.samples, 30);
    assert!(report.meets_thresholds(profile));
}

#[test]
fn thirty_minute_soak_profile_meets_queue_and_memory_contracts() {
    let profile = SoakProfile::thirty_minute();
    let report = run_bounded_memory_soak(profile).expect("30-minute profile should be valid");

    assert_eq!(profile.duration, Duration::from_secs(30 * 60));
    assert_eq!(report.samples, 1800);
    assert!(report.queue_depth_p95_percent <= 80.0);
    assert!(report.rss_drift_percent <= 5.0);
    assert!(report.meets_thresholds(profile));
}

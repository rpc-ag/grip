use grip::domain::chaos_suite::{
    evaluate_chaos_suite, render_chaos_suite_report_markdown, ChaosFailure, ChaosScenario,
    ChaosSuiteError, ChaosSuiteThresholds, ControlPlaneOverloadObservation,
    DependencyOutageObservation, RegionPartitionObservation,
};
use std::env;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

#[test]
fn phase04_chaos_suite_generates_report_for_dependency_partition_and_overload() {
    let thresholds = ChaosSuiteThresholds::new(
        Duration::from_secs(env_u64("PHASE04_DEPENDENCY_RECOVERY_MAX_SECS", 60)),
        env_u16("PHASE04_DEPENDENCY_RECOVERY_MIN_BPS", 9_900),
        Duration::from_secs(env_u64("PHASE04_REGION_PROPAGATION_P99_MAX_SECS", 5)),
        Duration::from_secs(env_u64("PHASE04_REGION_STALE_HEALTH_MAX_SECS", 15)),
        Duration::from_secs(env_u64("PHASE04_CONTROL_PLANE_SATURATION_MAX_SECS", 30)),
    )
    .expect("thresholds");

    let scale = env_u32("PHASE04_CHAOS_SCALE", 1);
    let dependency_outage = DependencyOutageObservation::new(
        env_u16(
            "PHASE04_DEPENDENCY_RECOVERED_SESSIONS_BPS",
            9_950u16.saturating_sub(scale.saturating_sub(1) as u16 * 10),
        ),
        Duration::from_secs(env_u64(
            "PHASE04_DEPENDENCY_RECOVERY_OBSERVED_SECS",
            40_u64.saturating_add(u64::from(scale.saturating_sub(1)) * 10),
        )),
    )
    .expect("dependency outage observation");
    let region_partition = RegionPartitionObservation::new(
        Duration::from_secs(env_u64(
            "PHASE04_REGION_PROPAGATION_P99_OBSERVED_SECS",
            4_u64.saturating_add(u64::from(scale.saturating_sub(1))),
        )),
        Duration::from_secs(env_u64(
            "PHASE04_REGION_STALE_HEALTH_OBSERVED_SECS",
            10_u64.saturating_add(u64::from(scale.saturating_sub(1)) * 2),
        )),
    )
    .expect("region partition observation");
    let control_plane_overload = ControlPlaneOverloadObservation::new(
        Duration::from_secs(env_u64(
            "PHASE04_CONTROL_PLANE_SATURATION_OBSERVED_SECS",
            20_u64.saturating_add(u64::from(scale.saturating_sub(1)) * 5),
        )),
        env_bool("PHASE04_CONTROL_PLANE_REJECT_ON_OVERFLOW", true),
        env_u64("PHASE04_CONTROL_PLANE_SILENT_DROP_COUNT", 0),
    )
    .expect("control-plane overload observation");

    let evaluation = evaluate_chaos_suite(
        dependency_outage,
        region_partition,
        control_plane_overload,
        thresholds,
    );
    let report = render_chaos_suite_report_markdown(
        dependency_outage,
        region_partition,
        control_plane_overload,
        thresholds,
        &evaluation,
    );
    let report_path = env_path(
        "PHASE04_CHAOS_REPORT_PATH",
        "ci-artifacts/phase04-chaos/phase04-chaos-suite-report.md",
    );
    if let Some(parent) = report_path.parent() {
        fs::create_dir_all(parent).expect("create report parent directory");
    }
    fs::write(&report_path, report).expect("write chaos report");

    let report_contents = fs::read_to_string(&report_path).expect("read chaos report");
    assert!(report_contents.contains("# Phase 04 Chaos Suite Report"));
    assert!(report_contents.contains("`dependency_outage`"));
    assert!(report_contents.contains("`region_partition`"));
    assert!(report_contents.contains("`control_plane_overload`"));
    assert!(report_contents.contains("overall result"));

    if !evaluation.passed {
        let failed = evaluation
            .failed_scenarios()
            .iter()
            .map(|scenario| scenario.label())
            .collect::<Vec<_>>()
            .join(", ");
        panic!("phase04 chaos suite failed for: {failed}");
    }
}

#[test]
fn chaos_suite_flags_dependency_partition_and_overload_failures() {
    let thresholds = ChaosSuiteThresholds::default();
    let dependency_outage =
        DependencyOutageObservation::new(9_800, Duration::from_secs(70)).expect("observation");
    let region_partition =
        RegionPartitionObservation::new(Duration::from_secs(8), Duration::from_secs(18))
            .expect("observation");
    let control_plane_overload =
        ControlPlaneOverloadObservation::new(Duration::from_secs(45), false, 3)
            .expect("observation");

    let evaluation = evaluate_chaos_suite(
        dependency_outage,
        region_partition,
        control_plane_overload,
        thresholds,
    );

    assert!(!evaluation.passed);
    assert!(evaluation
        .failed_scenarios()
        .contains(&ChaosScenario::DependencyOutage));
    assert!(evaluation
        .failed_scenarios()
        .contains(&ChaosScenario::RegionPartition));
    assert!(evaluation
        .failed_scenarios()
        .contains(&ChaosScenario::ControlPlaneOverload));

    let dependency = evaluation
        .results
        .iter()
        .find(|result| result.scenario == ChaosScenario::DependencyOutage)
        .expect("dependency result");
    assert!(dependency.failures.iter().any(|failure| {
        matches!(
            failure,
            ChaosFailure::DependencyRecoveryRateBelowTarget { .. }
        )
    }));
    assert!(dependency
        .failures
        .iter()
        .any(|failure| { matches!(failure, ChaosFailure::DependencyRecoveryTimeExceeded { .. }) }));

    let partition = evaluation
        .results
        .iter()
        .find(|result| result.scenario == ChaosScenario::RegionPartition)
        .expect("region partition result");
    assert!(partition
        .failures
        .iter()
        .any(|failure| matches!(failure, ChaosFailure::RegionPropagationExceeded { .. })));
    assert!(partition
        .failures
        .iter()
        .any(|failure| matches!(failure, ChaosFailure::RegionStaleHealthExceeded { .. })));

    let overload = evaluation
        .results
        .iter()
        .find(|result| result.scenario == ChaosScenario::ControlPlaneOverload)
        .expect("control-plane result");
    assert!(overload
        .failures
        .iter()
        .any(|failure| { matches!(failure, ChaosFailure::ControlPlaneSaturationExceeded { .. }) }));
    assert!(overload
        .failures
        .iter()
        .any(|failure| matches!(failure, ChaosFailure::OverflowRejectPolicyDisabled)));
    assert!(overload.failures.iter().any(
        |failure| matches!(failure, ChaosFailure::SilentDropDetected { count } if *count == 3)
    ));
}

#[test]
fn chaos_suite_rejects_invalid_thresholds_and_observations() {
    assert!(matches!(
        ChaosSuiteThresholds::new(
            Duration::ZERO,
            9_900,
            Duration::from_secs(5),
            Duration::from_secs(15),
            Duration::from_secs(30),
        ),
        Err(ChaosSuiteError::InvalidDependencyRecoveryMax)
    ));
    assert!(matches!(
        ChaosSuiteThresholds::new(
            Duration::from_secs(60),
            0,
            Duration::from_secs(5),
            Duration::from_secs(15),
            Duration::from_secs(30),
        ),
        Err(ChaosSuiteError::InvalidDependencyRecoveryMinBps)
    ));
    assert!(matches!(
        RegionPartitionObservation::new(Duration::ZERO, Duration::from_secs(15)),
        Err(ChaosSuiteError::InvalidObservedPropagation)
    ));
    assert!(matches!(
        ControlPlaneOverloadObservation::new(Duration::ZERO, true, 0),
        Err(ChaosSuiteError::InvalidObservedSaturationDuration)
    ));
}

fn env_u16(name: &str, default: u16) -> u16 {
    env::var(name)
        .ok()
        .and_then(|value| value.parse::<u16>().ok())
        .unwrap_or(default)
}

fn env_u32(name: &str, default: u32) -> u32 {
    env::var(name)
        .ok()
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(default)
}

fn env_u64(name: &str, default: u64) -> u64 {
    env::var(name)
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(default)
}

fn env_bool(name: &str, default: bool) -> bool {
    env::var(name)
        .ok()
        .and_then(|value| {
            let normalized = value.trim().to_ascii_lowercase();
            match normalized.as_str() {
                "1" | "true" | "yes" | "on" => Some(true),
                "0" | "false" | "no" | "off" => Some(false),
                _ => None,
            }
        })
        .unwrap_or(default)
}

fn env_path(name: &str, default: &str) -> PathBuf {
    env::var(name)
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(default))
}

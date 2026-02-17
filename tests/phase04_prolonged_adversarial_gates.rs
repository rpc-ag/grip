use grip::domain::prolonged_adversarial_gate::{
    evaluate_prolonged_adversarial_gate, render_prolonged_adversarial_gate_report_markdown,
    ProlongedAdversarialGateError, ProlongedAdversarialGateFailure,
    ProlongedAdversarialGateThresholds, ProlongedAdversarialObservation,
};
use std::env;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

#[test]
fn phase04_prolonged_adversarial_gate_generates_report_for_failure_injection_and_security_gates() {
    let thresholds = ProlongedAdversarialGateThresholds::new(
        Duration::from_secs(env_u64("PHASE04_PROLONGED_MIN_CAMPAIGN_SECS", 6 * 60 * 60)),
        env_u32("PHASE04_PROLONGED_MIN_FAILURE_INJECTION_RUNS", 200),
        env_u16(
            "PHASE04_PROLONGED_MIN_FAILURE_INJECTION_PASS_RATE_BPS",
            9_900,
        ),
        env_u32("PHASE04_PROLONGED_MAX_CONTROL_PLANE_P99_LATENCY_MS", 750),
    )
    .expect("thresholds");

    let observation = ProlongedAdversarialObservation::new(
        Duration::from_secs(env_u64(
            "PHASE04_PROLONGED_CAMPAIGN_DURATION_SECS",
            8 * 60 * 60,
        )),
        env_u32("PHASE04_PROLONGED_FAILURE_INJECTION_RUNS", 400),
        env_u16("PHASE04_PROLONGED_FAILURE_INJECTION_PASS_RATE_BPS", 9_950),
        env_bool("PHASE04_PROLONGED_CHAOS_SUITE_PASSED", true),
        env_u8("PHASE04_PROLONGED_CHAOS_FAILED_SCENARIOS", 0),
        env_u32("PHASE04_PROLONGED_CONTROL_PLANE_P99_LATENCY_MS", 620),
        env_u32("PHASE04_PROLONGED_UNAUTHORIZED_BYPASS_COUNT", 0),
        env_u32("PHASE04_PROLONGED_SANDBOX_ESCAPE_COUNT", 0),
        env_u32("PHASE04_PROLONGED_RUNTIME_PANIC_COUNT", 0),
    )
    .expect("observation");

    let evaluation = evaluate_prolonged_adversarial_gate(observation, thresholds);
    let report =
        render_prolonged_adversarial_gate_report_markdown(observation, thresholds, &evaluation);

    let report_path = env_path(
        "PHASE04_PROLONGED_ADVERSARIAL_REPORT_PATH",
        "ci-artifacts/phase04-adversarial-gates/phase04-prolonged-adversarial-gates-report.md",
    );
    if let Some(parent) = report_path.parent() {
        fs::create_dir_all(parent).expect("create report parent directory");
    }
    fs::write(&report_path, report).expect("write prolonged adversarial report");

    let report_contents =
        fs::read_to_string(&report_path).expect("read prolonged adversarial report");
    assert!(report_contents.contains("# Phase 04 Prolonged Adversarial Gate Report"));
    assert!(report_contents.contains("failure_injection_runs"));
    assert!(report_contents.contains("unauthorized_bypass_count"));
    assert!(report_contents.contains("sandbox_escape_count"));
    assert!(report_contents.contains("runtime_panic_count"));
    assert!(report_contents.contains("overall result: **pass**"));

    if !evaluation.passed {
        panic!("phase04 prolonged adversarial gate unexpectedly failed");
    }
}

#[test]
fn prolonged_adversarial_gate_flags_performance_and_security_failures() {
    let thresholds = ProlongedAdversarialGateThresholds::default();
    let observation = ProlongedAdversarialObservation::new(
        Duration::from_secs(2 * 60 * 60),
        120,
        9_700,
        false,
        2,
        1_200,
        1,
        1,
        3,
    )
    .expect("observation");

    let evaluation = evaluate_prolonged_adversarial_gate(observation, thresholds);
    assert!(!evaluation.passed);

    assert!(evaluation.failures.iter().any(|failure| matches!(
        failure,
        ProlongedAdversarialGateFailure::CampaignDurationTooShort { .. }
    )));
    assert!(evaluation.failures.iter().any(|failure| matches!(
        failure,
        ProlongedAdversarialGateFailure::FailureInjectionRunsBelowMinimum { .. }
    )));
    assert!(evaluation.failures.iter().any(|failure| matches!(
        failure,
        ProlongedAdversarialGateFailure::FailureInjectionPassRateBelowMinimum { .. }
    )));
    assert!(evaluation
        .failures
        .iter()
        .any(|failure| matches!(failure, ProlongedAdversarialGateFailure::ChaosSuiteFailureDetected { failed_scenarios } if *failed_scenarios == 2)));
    assert!(evaluation.failures.iter().any(|failure| matches!(
        failure,
        ProlongedAdversarialGateFailure::ControlPlaneLatencyExceeded { .. }
    )));
    assert!(evaluation
        .failures
        .iter()
        .any(|failure| matches!(failure, ProlongedAdversarialGateFailure::UnauthorizedBypassDetected { count } if *count == 1)));
    assert!(evaluation
        .failures
        .iter()
        .any(|failure| matches!(failure, ProlongedAdversarialGateFailure::SandboxEscapeDetected { count } if *count == 1)));
    assert!(evaluation
        .failures
        .iter()
        .any(|failure| matches!(failure, ProlongedAdversarialGateFailure::RuntimePanicDetected { count } if *count == 3)));
}

#[test]
fn prolonged_adversarial_gate_rejects_invalid_thresholds_and_observations() {
    assert!(matches!(
        ProlongedAdversarialGateThresholds::new(Duration::ZERO, 200, 9_900, 750),
        Err(ProlongedAdversarialGateError::InvalidCampaignDurationThreshold)
    ));
    assert!(matches!(
        ProlongedAdversarialGateThresholds::new(Duration::from_secs(60), 0, 9_900, 750),
        Err(ProlongedAdversarialGateError::InvalidFailureInjectionRunThreshold)
    ));
    assert!(matches!(
        ProlongedAdversarialGateThresholds::new(Duration::from_secs(60), 200, 10_001, 750),
        Err(ProlongedAdversarialGateError::InvalidFailureInjectionPassRateThreshold)
    ));
    assert!(matches!(
        ProlongedAdversarialObservation::new(
            Duration::from_secs(60),
            200,
            10_001,
            true,
            0,
            500,
            0,
            0,
            0
        ),
        Err(ProlongedAdversarialGateError::InvalidObservedFailureInjectionPassRate)
    ));
}

fn env_u8(name: &str, default: u8) -> u8 {
    env::var(name)
        .ok()
        .and_then(|value| value.parse::<u8>().ok())
        .unwrap_or(default)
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

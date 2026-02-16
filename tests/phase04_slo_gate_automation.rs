use grip::domain::slo_gate_automation::{
    evaluate_slo_gates, render_slo_report_markdown, SloGateDimension, SloGateSnapshot,
    SloGateThresholds,
};
use std::env;
use std::fs;
use std::path::PathBuf;

#[test]
fn phase04_slo_gate_automation_generates_pipeline_report_and_blocks_on_breach() {
    let scale = env_u32("PHASE04_SLO_SCALE", 1);
    let thresholds = SloGateThresholds::new(
        env_u64("PHASE04_LATENCY_P99_MAX_MS", 200),
        env_u16("PHASE04_ERROR_RATE_MAX_BPS", 100),
        env_u16("PHASE04_SATURATION_MAX_BPS", 9000),
        env_u32("PHASE04_COST_MAX_CENTS_PER_MILLION", 250),
    )
    .expect("thresholds");
    let snapshot = synthetic_snapshot(scale).expect("snapshot");
    let evaluation = evaluate_slo_gates(snapshot, thresholds);

    let report_path = env_path(
        "PHASE04_SLO_REPORT_PATH",
        "ci-artifacts/phase04-slo/phase04-slo-gate-report.md",
    );
    if let Some(parent) = report_path.parent() {
        fs::create_dir_all(parent).expect("create report dir");
    }
    let report = render_slo_report_markdown(snapshot, thresholds, &evaluation);
    fs::write(&report_path, report).expect("write report");

    let report_contents = fs::read_to_string(&report_path).expect("read report");
    assert!(report_contents.contains("# Phase 04 SLO Gate Report"));
    assert!(report_contents.contains("`latency_p99_ms`"));
    assert!(report_contents.contains("`error_rate_bps`"));
    assert!(report_contents.contains("`saturation_bps`"));
    assert!(report_contents.contains("`cost_cents_per_million`"));
    assert!(report_contents.contains("overall result"));

    if !evaluation.passed {
        let failed = evaluation
            .failed_dimensions()
            .iter()
            .map(|gate| gate.label())
            .collect::<Vec<_>>()
            .join(", ");
        panic!("phase04 SLO gate failed for: {failed}");
    }
}

#[test]
fn slo_gate_evaluation_flags_each_gate_dimension_when_over_budget() {
    let thresholds = SloGateThresholds::new(200, 100, 9000, 250).expect("thresholds");
    let snapshot = SloGateSnapshot::new(250, 120, 9500, 320).expect("snapshot");
    let evaluation = evaluate_slo_gates(snapshot, thresholds);

    assert!(!evaluation.passed);
    assert!(evaluation
        .failed_dimensions()
        .contains(&SloGateDimension::Latency));
    assert!(evaluation
        .failed_dimensions()
        .contains(&SloGateDimension::ErrorRate));
    assert!(evaluation
        .failed_dimensions()
        .contains(&SloGateDimension::Saturation));
    assert!(evaluation
        .failed_dimensions()
        .contains(&SloGateDimension::Cost));
}

fn synthetic_snapshot(
    scale: u32,
) -> Result<SloGateSnapshot, grip::domain::slo_gate_automation::SloGateAutomationError> {
    let latency = 120_u64.saturating_mul(u64::from(scale));
    let error_rate = 35_u16.saturating_mul(scale as u16);
    let saturation =
        6500_u16.saturating_add(1200_u16.saturating_mul(scale.saturating_sub(1) as u16));
    let cost = 120_u32.saturating_mul(scale);
    SloGateSnapshot::new(latency, error_rate, saturation, cost)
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

fn env_path(name: &str, default: &str) -> PathBuf {
    env::var(name)
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(default))
}

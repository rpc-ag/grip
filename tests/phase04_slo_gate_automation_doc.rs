use std::fs;

#[test]
fn phase04_slo_gate_automation_doc_covers_latency_error_saturation_cost_and_runner_inputs() {
    let doc = fs::read_to_string("docs/phase04-slo-gate-automation.md")
        .expect("phase04 slo gate automation doc should exist");

    assert!(doc.contains("# Phase 04 SLO Gate Automation"));
    assert!(doc.contains("latency"));
    assert!(doc.contains("error-rate"));
    assert!(doc.contains("saturation"));
    assert!(doc.contains("cost"));
    assert!(doc.contains("src/domain/slo_gate_automation.rs"));
    assert!(doc.contains("scripts/phase04-slo-gate-check.sh"));
    assert!(doc.contains("PHASE04_LATENCY_P99_MAX_MS"));
    assert!(doc.contains("PHASE04_ERROR_RATE_MAX_BPS"));
    assert!(doc.contains("PHASE04_SATURATION_MAX_BPS"));
    assert!(doc.contains("PHASE04_COST_MAX_CENTS_PER_MILLION"));
    assert!(doc.contains("phase04-slo-gate-report.md"));
}

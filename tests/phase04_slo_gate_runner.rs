use std::fs;

#[test]
fn phase04_slo_gate_runner_invokes_gate_tests_and_prints_report() {
    let script = fs::read_to_string("scripts/phase04-slo-gate-check.sh")
        .expect("phase04 slo gate runner script should exist");

    assert!(script.contains("PHASE04_SLO_SCALE"));
    assert!(script.contains("PHASE04_LATENCY_P99_MAX_MS"));
    assert!(script.contains("PHASE04_ERROR_RATE_MAX_BPS"));
    assert!(script.contains("PHASE04_SATURATION_MAX_BPS"));
    assert!(script.contains("PHASE04_COST_MAX_CENTS_PER_MILLION"));
    assert!(script.contains("PHASE04_SLO_REPORT_PATH"));
    assert!(script.contains(
        "cargo test --test phase04_slo_gate_automation --test phase04_slo_gate_automation_doc --test phase04_slo_gate_runner"
    ));
    assert!(script.contains("cat \"${PHASE04_SLO_REPORT_PATH}\""));
}

use std::fs;

#[test]
fn phase04_slo_gate_block_drill_script_enforces_failure_expectation() {
    let script = fs::read_to_string("scripts/phase04-slo-gate-block-drill.sh")
        .expect("phase04 slo gate blocking drill script should exist");

    assert!(script.contains("PHASE04_LATENCY_P99_MAX_MS=10"));
    assert!(script.contains("bash scripts/phase04-slo-gate-check.sh"));
    assert!(script.contains("if [[ \"${EXIT_CODE}\" -eq 0 ]]; then"));
    assert!(script.contains("expected SLO gate failure, but command succeeded"));
    assert!(script.contains("release gate would block deployment"));
}

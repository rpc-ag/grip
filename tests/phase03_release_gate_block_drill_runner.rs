use std::fs;

#[test]
fn phase03_release_gate_block_drill_script_enforces_failure_expectation() {
    let script = fs::read_to_string("scripts/phase03-release-gate-block-drill.sh")
        .expect("phase03 release gate blocking drill script should exist");

    assert!(script.contains("PHASE03_BUDGET_HARD_LIMIT_MIB=1"));
    assert!(script.contains("scripts/phase03-budget-gate-load.sh"));
    assert!(script.contains("if [[ \"${EXIT_CODE}\" -eq 0 ]]; then"));
    assert!(script.contains("expected budget gate failure, but command succeeded"));
    assert!(script.contains("release gate would block deployment"));
}

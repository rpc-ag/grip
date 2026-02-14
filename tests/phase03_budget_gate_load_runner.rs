use std::fs;

#[test]
fn phase03_budget_gate_runner_invokes_budget_load_tests_and_prints_report() {
    let script = fs::read_to_string("scripts/phase03-budget-gate-load.sh")
        .expect("phase03 budget gate runner script should exist");

    assert!(script.contains("PHASE03_BUDGET_SCALE"));
    assert!(script.contains("PHASE03_BUDGET_HARD_LIMIT_MIB"));
    assert!(script.contains("PHASE03_BUDGET_REPORT_PATH"));
    assert!(script.contains("cargo test --test phase03_budget_gate_load --test phase03_budget_gate_load_doc --test phase03_budget_gate_load_runner"));
    assert!(script.contains("cat \"${PHASE03_BUDGET_REPORT_PATH}\""));
}

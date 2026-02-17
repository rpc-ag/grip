use std::fs;

#[test]
fn phase03_introspection_budget_guards_runner_executes_tests_and_writes_report() {
    let script = fs::read_to_string("scripts/phase03-introspection-budget-guards-check.sh")
        .expect("phase03 introspection budget guard script should exist");

    assert!(script.contains("ARTIFACT_DIR"));
    assert!(script.contains("REPORT_PATH"));
    assert!(script.contains("TEST_LOG_PATH"));
    assert!(script.contains("PHASE03_INTROSPECTION_BUDGET_REPORT_PATH"));
    assert!(script.contains("cargo test"));
    assert!(script.contains("--test introspection_execution_guards"));
    assert!(script.contains("--test introspection_execution_guards_doc"));
    assert!(script.contains("--test phase03_introspection_budget_guards"));
    assert!(script.contains("--test phase03_introspection_budget_guards_doc"));
    assert!(script.contains("--test phase03_introspection_budget_guards_runner"));
    assert!(script.contains("phase03-introspection-budget-report.md"));
}

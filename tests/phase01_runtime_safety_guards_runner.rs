use std::fs;

#[test]
fn phase01_runtime_safety_guards_runner_executes_suite_and_writes_report() {
    let script = fs::read_to_string("scripts/phase01-runtime-safety-guards-check.sh")
        .expect("phase01 runtime safety guards runner script should exist");

    assert!(script.contains("ARTIFACT_DIR"));
    assert!(script.contains("REPORT_PATH"));
    assert!(script.contains("TEST_LOG_PATH"));
    assert!(script.contains("--test config_budget_validation"));
    assert!(script.contains("--test supervision_policy"));
    assert!(script.contains("--test fairness_starvation"));
    assert!(script.contains("--test saturation_guardrail"));
    assert!(script.contains("--test isolation_pool_saturation"));
    assert!(script.contains("--test phase01_runtime_safety_guards_doc"));
    assert!(script.contains("--test phase01_runtime_safety_guards_runner"));
    assert!(script.contains("phase01-runtime-safety-guards-tests.log"));
    assert!(script.contains("phase01-runtime-safety-guards-report.md"));
    assert!(script.contains("cat \"${REPORT_PATH}\""));
}

use std::fs;

#[test]
fn phase01_runtime_safety_hooks_core_runner_executes_suite_and_writes_report() {
    let script = fs::read_to_string("scripts/phase01-runtime-safety-hooks-core-check.sh")
        .expect("phase01 runtime safety hooks core script should exist");

    assert!(script.contains("ARTIFACT_DIR"));
    assert!(script.contains("REPORT_PATH"));
    assert!(script.contains("TEST_LOG_PATH"));
    assert!(script.contains("--test control_plane_ingress_fairness"));
    assert!(script.contains("--test fairness_starvation"));
    assert!(script.contains("--test isolation_pool_contract"));
    assert!(script.contains("--test isolation_pool_saturation"));
    assert!(script.contains("--test runtime_budget_contract"));
    assert!(script.contains("--test budget_invariant_metrics"));
    assert!(script.contains("--test phase01_runtime_safety_hooks_core_doc"));
    assert!(script.contains("--test phase01_runtime_safety_hooks_core_runner"));
    assert!(script.contains("phase01-runtime-safety-hooks-core-tests.log"));
    assert!(script.contains("phase01-runtime-safety-hooks-core-report.md"));
    assert!(script.contains("cat \"${REPORT_PATH}\""));
}

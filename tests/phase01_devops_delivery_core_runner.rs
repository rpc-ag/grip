use std::fs;

#[test]
fn phase01_devops_delivery_core_runner_executes_suite_and_writes_report() {
    let script = fs::read_to_string("scripts/phase01-devops-delivery-core-check.sh")
        .expect("phase01 devops delivery core runner script should exist");

    assert!(script.contains("ARTIFACT_DIR"));
    assert!(script.contains("REPORT_PATH"));
    assert!(script.contains("TEST_LOG_PATH"));
    assert!(script.contains("--test rust_house_gates_ci"));
    assert!(script.contains("--test async_debug_profile_tooling"));
    assert!(script.contains("--test feature_profiles_doc"));
    assert!(script.contains("--test phase01_devops_delivery_core_doc"));
    assert!(script.contains("--test phase01_devops_delivery_core_runner"));
    assert!(script.contains("phase01-devops-delivery-core-tests.log"));
    assert!(script.contains("phase01-devops-delivery-core-report.md"));
    assert!(script.contains("cat \"${REPORT_PATH}\""));
}

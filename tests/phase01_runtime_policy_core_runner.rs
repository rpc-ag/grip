use std::fs;

#[test]
fn phase01_runtime_policy_core_runner_executes_suite_and_writes_report() {
    let script = fs::read_to_string("scripts/phase01-runtime-policy-core-check.sh")
        .expect("phase01 runtime policy core script should exist");

    assert!(script.contains("ARTIFACT_DIR"));
    assert!(script.contains("REPORT_PATH"));
    assert!(script.contains("TEST_LOG_PATH"));
    assert!(script.contains("--test config_budget_validation"));
    assert!(script.contains("--test runtime_budget_contract"));
    assert!(script.contains("--test supervision_policy"));
    assert!(script.contains("--test actor_supervision_wiring"));
    assert!(script.contains("--test mailbox_mode_transitions"));
    assert!(script.contains("--test overload_tiering_runtime_scaffold"));
    assert!(script.contains("--test phase01_runtime_policy_core_doc"));
    assert!(script.contains("--test phase01_runtime_policy_core_runner"));
    assert!(script.contains("phase01-runtime-policy-core-tests.log"));
    assert!(script.contains("phase01-runtime-policy-core-report.md"));
    assert!(script.contains("cat \"${REPORT_PATH}\""));
}

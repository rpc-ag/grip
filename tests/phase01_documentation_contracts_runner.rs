use std::fs;

#[test]
fn phase01_documentation_contracts_runner_executes_suite_and_writes_report() {
    let script = fs::read_to_string("scripts/phase01-documentation-contracts-check.sh")
        .expect("phase01 documentation contracts runner script should exist");

    assert!(script.contains("ARTIFACT_DIR"));
    assert!(script.contains("REPORT_PATH"));
    assert!(script.contains("TEST_LOG_PATH"));
    assert!(script.contains("--test phase01_actor_ownership_capacity_doc"));
    assert!(script.contains("--test overload_tiering_adr"));
    assert!(script.contains("--test global_resource_budget_adr"));
    assert!(script.contains("--test supervision_policy_adr"));
    assert!(script.contains("--test lock_hierarchy_policy_doc"));
    assert!(script.contains("--test shutdown_runbook_doc"));
    assert!(script.contains("--test adr_structure"));
    assert!(script.contains("--test phase01_documentation_contracts_doc"));
    assert!(script.contains("--test phase01_documentation_contracts_runner"));
    assert!(script.contains("phase01-documentation-contracts-tests.log"));
    assert!(script.contains("phase01-documentation-contracts-report.md"));
    assert!(script.contains("cat \"${REPORT_PATH}\""));
}

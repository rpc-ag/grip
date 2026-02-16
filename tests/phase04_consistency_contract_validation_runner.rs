use std::fs;

#[test]
fn phase04_consistency_contract_script_runs_tests_and_writes_report() {
    let script = fs::read_to_string("scripts/phase04-consistency-contract-validation.sh")
        .expect("phase04 consistency contract validation script should exist");

    assert!(script.contains("ARTIFACT_DIR"));
    assert!(script.contains("REPORT_PATH"));
    assert!(script.contains("TEST_LOG_PATH"));
    assert!(script.contains("phase04_consistency_contract_validation"));
    assert!(script.contains("phase04_consistency_contract_validation_runner"));
    assert!(script.contains("phase04_consistency_contract_validation_doc"));
    assert!(script.contains(
        "Strong consistency contract under partition/failover: PASS"
    ));
    assert!(script.contains(
        "Eventual consistency convergence contract under partition/failover: PASS"
    ));
    assert!(script.contains(
        "Non-replicated consistency contract under partition/failover: PASS"
    ));
    assert!(script.contains("phase04-consistency-contract-report.md"));
}

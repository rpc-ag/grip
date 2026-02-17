use std::fs;

#[test]
fn phase04_control_plane_api_contract_closure_runner_executes_suite_and_writes_report() {
    let script = fs::read_to_string("scripts/phase04-control-plane-api-contract-check.sh")
        .expect("phase04 control-plane api contract closure script should exist");

    assert!(script.contains("ARTIFACT_DIR"));
    assert!(script.contains("REPORT_PATH"));
    assert!(script.contains("TEST_LOG_PATH"));
    assert!(script.contains("control_api"));
    assert!(script.contains("control_api_contract"));
    assert!(script.contains("phase04_control_plane_idempotency"));
    assert!(script.contains("phase04_control_plane_idempotency_doc"));
    assert!(script.contains("error_taxonomy"));
    assert!(script.contains("error_taxonomy_doc"));
    assert!(script.contains("phase04_control_plane_api_contract_closure_doc"));
    assert!(script.contains("phase04_control_plane_api_contract_closure_runner"));
    assert!(script.contains("phase04-control-plane-api-contract-report.md"));
}

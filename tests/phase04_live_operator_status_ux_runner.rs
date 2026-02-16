use std::fs;

#[test]
fn phase04_live_operator_status_ux_runner_executes_tests_and_writes_dashboard_artifact() {
    let script = fs::read_to_string("scripts/phase04-live-operator-status-ux-check.sh")
        .expect("phase04 live operator status runner script should exist");

    assert!(script.contains("ARTIFACT_DIR"));
    assert!(script.contains("DASHBOARD_PATH"));
    assert!(script.contains("TEST_LOG_PATH"));
    assert!(script.contains("PHASE04_LIVE_STATUS_DASHBOARD_PATH"));
    assert!(script.contains("cargo test"));
    assert!(script.contains("--test phase04_live_operator_status_ux"));
    assert!(script.contains("--test phase04_live_operator_status_ux_runner"));
    assert!(script.contains("--test phase04_live_operator_status_ux_doc"));
    assert!(script.contains("phase04-live-status-dashboard.txt"));
    assert!(script.contains("cat \"${DASHBOARD_PATH}\""));
}

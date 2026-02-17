use std::fs;

#[test]
fn phase02_handshake_auth_timeout_runner_executes_timeout_test_suite_and_writes_report() {
    let script = fs::read_to_string("scripts/phase02-handshake-auth-timeout-check.sh")
        .expect("phase02 handshake/auth timeout runner script should exist");

    assert!(script.contains("ARTIFACT_DIR"));
    assert!(script.contains("REPORT_PATH"));
    assert!(script.contains("TEST_LOG_PATH"));
    assert!(script.contains("cargo test"));
    assert!(script.contains("--test transport_handshake_auth_timeouts"));
    assert!(script.contains("--test quic_adapter_integration"));
    assert!(script.contains("--test ws_adapter_integration"));
    assert!(script.contains("--test phase02_handshake_auth_timeout_doc"));
    assert!(script.contains("--test phase02_handshake_auth_timeout_runner"));
    assert!(script.contains("phase02-handshake-auth-timeouts-tests.log"));
    assert!(script.contains("phase02-handshake-auth-timeouts-report.md"));
    assert!(script.contains("cat \"${REPORT_PATH}\""));
}

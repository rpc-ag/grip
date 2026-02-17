use std::fs;

#[test]
fn phase02_transport_engineering_core_runner_executes_suite_and_writes_report() {
    let script = fs::read_to_string("scripts/phase02-transport-engineering-core-check.sh")
        .expect("phase02 transport engineering core runner script should exist");

    assert!(script.contains("ARTIFACT_DIR"));
    assert!(script.contains("REPORT_PATH"));
    assert!(script.contains("TEST_LOG_PATH"));
    assert!(script.contains("cargo test"));
    assert!(script.contains("--test quic_adapter_integration"));
    assert!(script.contains("--test ws_adapter_integration"));
    assert!(script.contains("--test transport_adapter_conformance_compile"));
    assert!(script.contains("--test transport_adapter_parity_conformance"));
    assert!(script.contains("--test reconnect_storm_multi_client"));
    assert!(script.contains("--test phase02_transport_engineering_core_doc"));
    assert!(script.contains("--test phase02_transport_engineering_core_runner"));
    assert!(script.contains("cargo test reconnect::tests --lib"));
    assert!(script.contains("phase02-transport-engineering-core-tests.log"));
    assert!(script.contains("phase02-transport-engineering-core-report.md"));
    assert!(script.contains("cat \"${REPORT_PATH}\""));
}

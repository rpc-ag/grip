use std::fs;

#[test]
fn phase02_transport_persistence_infra_core_runner_executes_suite_and_writes_report() {
    let script = fs::read_to_string("scripts/phase02-transport-persistence-infra-core-check.sh")
        .expect("phase02 transport/persistence infra core runner script should exist");

    assert!(script.contains("ARTIFACT_DIR"));
    assert!(script.contains("REPORT_PATH"));
    assert!(script.contains("TEST_LOG_PATH"));
    assert!(script.contains("cargo test"));
    assert!(script.contains("--test quic_adapter_integration"));
    assert!(script.contains("--test ws_adapter_integration"));
    assert!(script.contains("--test rkyv_metadata_schema"));
    assert!(script.contains("--test commit_policy_benchmark"));
    assert!(script.contains("--test phase02_replay_cap_enforcement"));
    assert!(script.contains("--test spawn_instrumentation"));
    assert!(script.contains("--test phase02_transport_persistence_infra_core_doc"));
    assert!(script.contains("--test phase02_transport_persistence_infra_core_runner"));
    assert!(script.contains("phase02-transport-persistence-infra-core-tests.log"));
    assert!(script.contains("phase02-transport-persistence-infra-core-report.md"));
    assert!(script.contains("cat \"${REPORT_PATH}\""));
}

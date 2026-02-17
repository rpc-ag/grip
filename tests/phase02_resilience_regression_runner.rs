use std::fs;

#[test]
fn phase02_resilience_regression_runner_executes_all_phase02_reliability_suites() {
    let script = fs::read_to_string("scripts/phase02-resilience-regression-check.sh")
        .expect("phase02 resilience/regression runner script should exist");

    assert!(script.contains("ARTIFACT_DIR"));
    assert!(script.contains("REPORT_PATH"));
    assert!(script.contains("TEST_LOG_PATH"));
    assert!(script.contains("cargo test"));

    assert!(script.contains("--test packet_loss_chaos"));
    assert!(script.contains("--test reconnect_storm_multi_client"));
    assert!(script.contains("--test persistence_crash_recovery"));
    assert!(script.contains("--test replay_memory_bounds"));
    assert!(script.contains("--test buffer_reuse_soak"));
    assert!(script.contains("--test rkyv_metadata_schema"));
    assert!(script.contains("--test rkyv_validation_fuzz"));
    assert!(script.contains("--test transport_adapter_parity_conformance"));
    assert!(script.contains("--test transport_adapter_conformance_compile"));
    assert!(script.contains("--test phase02_transport_golden_trace_doc"));

    assert!(script.contains("--test phase02_resilience_regression_doc"));
    assert!(script.contains("--test phase02_resilience_regression_runner"));
    assert!(script.contains("phase02-resilience-regression-tests.log"));
    assert!(script.contains("phase02-resilience-regression-report.md"));
    assert!(script.contains("cat \"${REPORT_PATH}\""));
}

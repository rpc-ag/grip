use std::fs;

#[test]
fn phase02_main_transport_persistence_dod_runner_executes_suite_and_writes_report() {
    let script = fs::read_to_string("scripts/phase02-main-transport-persistence-dod-check.sh")
        .expect("phase02 main transport/persistence dod runner should exist");

    assert!(script.contains("PHASE02_MAIN_DOD_REPORT_PATH"));
    assert!(script.contains("PHASE02_MAIN_DOD_TEST_LOG_PATH"));
    assert!(script.contains("quic_adapter_integration"));
    assert!(script.contains("ws_adapter_integration"));
    assert!(script.contains("transport_adapter_conformance_compile"));
    assert!(script.contains("transport_adapter_parity_conformance"));
    assert!(script.contains("persistence_write_actor"));
    assert!(script.contains("replay_chunk_streaming"));
    assert!(script.contains("replay_memory_bounds"));
    assert!(script.contains("packet_loss_chaos"));
    assert!(script.contains("reconnect_storm_multi_client"));
    assert!(script.contains("buffer_reuse_soak"));
    assert!(script.contains("rkyv_metadata_schema"));
    assert!(script.contains("data_plane_metadata_schema_doc"));
    assert!(script.contains("transport_persistence_metrics_exporter"));
    assert!(script.contains("commit_policy_benchmark"));
    assert!(script.contains("phase02_commit_policy_benchmark_doc"));
    assert!(script.contains("phase02_commit_policy_benchmark_runner"));
    assert!(script.contains("phase02_main_transport_persistence_dod_doc"));
    assert!(script.contains("phase02_main_transport_persistence_dod_runner"));
    assert!(script.contains("phase02-main-dod-report.md"));
    assert!(script.contains("cat \"${PHASE02_MAIN_DOD_REPORT_PATH}\""));
}

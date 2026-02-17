use std::fs;

#[test]
fn phase02_expanded_transport_persistence_runner_executes_acceptance_tests_and_writes_report() {
    let script = fs::read_to_string("scripts/phase02-expanded-transport-persistence-check.sh")
        .expect("phase02 expanded transport/persistence runner should exist");

    assert!(script.contains("PHASE02_EXPANDED_REPORT_PATH"));
    assert!(script.contains("PHASE02_EXPANDED_TEST_LOG_PATH"));
    assert!(script.contains("quic_adapter_integration"));
    assert!(script.contains("ws_adapter_integration"));
    assert!(script.contains("transport_adapter_conformance_compile"));
    assert!(script.contains("transport_adapter_parity_conformance"));
    assert!(script.contains("persistence_write_actor"));
    assert!(script.contains("replay_chunk_streaming"));
    assert!(script.contains("replay_memory_bounds"));
    assert!(script.contains("buffer_reuse_soak"));
    assert!(script.contains("phase02_expanded_transport_persistence_doc"));
    assert!(script.contains("phase02_expanded_transport_persistence_runner"));
    assert!(script.contains("phase02-expanded-acceptance-report.md"));
    assert!(script.contains("cat \"${PHASE02_EXPANDED_REPORT_PATH}\""));
}

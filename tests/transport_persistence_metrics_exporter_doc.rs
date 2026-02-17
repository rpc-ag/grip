use std::fs;

#[test]
fn transport_persistence_metrics_exporter_doc_covers_endpoint_and_staging_visibility() {
    let doc = fs::read_to_string("docs/transport-persistence-metrics-exporter.md")
        .expect("transport/persistence metrics exporter doc should exist");

    assert!(doc.contains("# Transport/Persistence Metrics Exporter (Phase 02)"));
    assert!(doc.contains("`/metrics`"));
    assert!(doc.contains("text/plain; version=0.0.4"));
    assert!(doc.contains("staging"));
    assert!(doc.contains("curl -s http://<staging-edge-host>:8787/metrics"));
    assert!(doc.contains("grip_transport_quic_connect_total"));
    assert!(doc.contains("grip_persistence_commit_total"));
    assert!(doc.contains("grip_persistence_commit_latency_ms_count"));
    assert!(doc.contains("grip_persistence_commit_latency_p99_ms"));
    assert!(doc.contains("grip_persistence_replay_start_to_first_byte_latency_ms_count"));
    assert!(doc.contains("grip_persistence_replay_start_to_first_byte_latency_p99_ms"));
    assert!(doc.contains("metrics_endpoint_exposes_transport_and_persistence_counters"));
}

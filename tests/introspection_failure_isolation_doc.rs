use std::fs;

#[test]
fn introspection_failure_isolation_doc_covers_degraded_signal_and_data_plane_continuity() {
    let doc = fs::read_to_string("docs/introspection-failure-isolation.md")
        .expect("introspection failure isolation doc should exist");

    assert!(doc.contains("# Introspection Failure Isolation (Phase 03)"));
    assert!(doc.contains("tests/introspection_failure_isolation.rs"));
    assert!(doc.contains("introspection_failure_isolation_keeps_data_plane_flow_running"));
    assert!(doc.contains("grip_decode_error_malformed_total"));
    assert!(doc.contains("TransportAdapterKind::Quic"));
    assert!(doc.contains("TransportAdapterKind::WebSocket"));
    assert!(doc.contains("transport send/recv frame flow"));
    assert!(doc.contains("cargo test --test introspection_failure_isolation --test introspection_failure_isolation_doc -- --test-threads=1"));
}

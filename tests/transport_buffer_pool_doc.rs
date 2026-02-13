use std::fs;

#[test]
fn transport_buffer_pool_doc_covers_lease_model_and_acceptance_threshold() {
    let doc = fs::read_to_string("docs/transport-buffer-pool.md")
        .expect("transport buffer pool doc should exist");

    assert!(doc.contains("# Transport Buffer Pool (Phase 02)"));
    assert!(doc.contains("sharded-slab"));
    assert!(doc.contains("TransportBufferPool::queue_frame"));
    assert!(doc.contains("TransportBufferPool::materialize_frame"));
    assert!(doc.contains("TransportBufferPoolConfig::disabled()"));
    assert!(doc.contains("+10%"));
    assert!(doc
        .contains("quic_buffer_pool_p99_fresh_allocations_stays_within_plus_10_percent_baseline"));
    assert!(
        doc.contains("ws_buffer_pool_p99_fresh_allocations_stays_within_plus_10_percent_baseline")
    );
}

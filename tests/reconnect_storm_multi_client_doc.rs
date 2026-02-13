use std::fs;

#[test]
fn reconnect_storm_multi_client_doc_covers_rate_and_queue_guards() {
    let doc = fs::read_to_string("docs/reconnect-storm-multi-client.md")
        .expect("reconnect storm multi-client doc should exist");

    assert!(doc.contains("# Reconnect Storm Multi-Client Harness (Phase 02)"));
    assert!(doc.contains("48"));
    assert!(doc.contains("Retry rate stays bounded"));
    assert!(doc.contains("Queue depth remains stable"));
    assert!(doc.contains("All clients reconnect successfully"));
    assert!(doc.contains("reconnect_storm_multi_client_harness_bounds_retry_rate_and_queue_depth"));
}

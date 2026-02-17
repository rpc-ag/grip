use std::fs;

#[test]
fn phase02_replay_cap_operations_doc_covers_defaults_caps_and_operational_impact() {
    let doc = fs::read_to_string("docs/replay-cap-operations.md")
        .expect("phase02 replay cap operations doc should exist");

    assert!(doc.contains("# Replay Cap Defaults and Operational Impact (Phase 02)"));
    assert!(doc.contains("DEFAULT_REPLAY_MAX_ITEMS = 256"));
    assert!(doc.contains("MAX_REPLAY_MAX_ITEMS = 1024"));
    assert!(doc.contains("DEFAULT_REPLAY_WINDOW_CAPACITY = 32"));
    assert!(doc.contains("MAX_REPLAY_WINDOW_CAPACITY = 128"));
    assert!(doc.contains("DEFAULT_REPLAY_CHUNK_TIMEOUT = 50ms"));
    assert!(doc.contains("max_items` clamped to `[1, 1024]"));
    assert!(doc.contains("window_capacity` clamped to `[1, 128]"));
    assert!(doc.contains("chunk_send_timeout >= 1ms"));
    assert!(doc.contains("Operational impact"));
    assert!(doc.contains("CTO guidance"));
    assert!(doc.contains("replay_stream_enforces_bounded_memory_limits_per_request"));
    assert!(doc.contains("replay_large_stream_rss_stays_within_budget"));
    assert!(doc.contains("replay_backpressure_timeout_maps_to_explicit_status_and_code"));
    assert!(doc.contains("replay_cap_enforces_hard_max_length_and_start_index_normalization"));
    assert!(doc.contains("replay_cap_honors_client_window_backpressure_timeout"));
}

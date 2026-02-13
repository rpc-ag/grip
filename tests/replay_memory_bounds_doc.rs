use std::fs;

#[test]
fn replay_memory_bounds_doc_covers_large_stream_rss_budget_contract() {
    let doc = fs::read_to_string("docs/replay-memory-bounds-tests.md")
        .expect("replay memory bounds doc should exist");

    assert!(doc.contains("# Replay Memory Bounds Tests (Phase 02)"));
    assert!(doc.contains("MAX_REPLAY_MAX_ITEMS"));
    assert!(doc.contains("MAX_REPLAY_WINDOW_CAPACITY"));
    assert!(doc.contains("RSS"));
    assert!(doc.contains("16 MiB"));
    assert!(doc.contains("replay_large_stream_rss_stays_within_budget"));
}

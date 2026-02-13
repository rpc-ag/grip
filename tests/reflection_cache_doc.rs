use std::fs;

#[test]
fn reflection_cache_doc_covers_bounded_ttl_contract_and_deterministic_tests() {
    let doc =
        fs::read_to_string("docs/reflection-cache.md").expect("reflection cache doc should exist");

    assert!(doc.contains("# Reflection Cache (Phase 03)"));
    assert!(doc.contains("src/introspection/cache.rs"));
    assert!(doc.contains("capacity"));
    assert!(doc.contains("ttl"));
    assert!(doc.contains("deterministic FIFO"));
    assert!(doc.contains("expires_at <= now"));
    assert!(doc.contains("reflection_cache_evicts_in_deterministic_fifo_order_at_capacity"));
    assert!(doc.contains("reflection_cache_expires_entries_deterministically_by_ttl_cutoff"));
    assert!(doc.contains("reflection_cache_produces_identical_snapshots_for_repeated_sequences"));
    assert!(doc.contains("cargo test --test reflection_cache -- --test-threads=1"));
}

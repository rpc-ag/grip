use std::fs;

#[test]
fn persistence_queue_backpressure_doc_includes_capacity_and_policy_matrix() {
    let doc = fs::read_to_string("docs/persistence-queue-backpressure-table.md")
        .expect("persistence queue/backpressure doc should exist");

    assert!(doc.contains("# Persistence Queue and Backpressure Matrix (Phase 02)"));
    assert!(doc.contains("DEFAULT_WRITE_QUEUE_CAPACITY = 1024"));
    assert!(doc.contains("DEFAULT_REPLAY_MAX_ITEMS = 256"));
    assert!(doc.contains("DEFAULT_REPLAY_WINDOW_CAPACITY = 32"));
    assert!(doc.contains("DEFAULT_REPLAY_CHUNK_TIMEOUT = 50ms"));

    assert!(doc.contains("PersistenceError::QueueOverflow"));
    assert!(doc.contains("PERSISTENCE_QUEUE_OVERFLOW"));
    assert!(doc.contains("REPLAY_BACKPRESSURE_TIMEOUT"));
    assert!(doc.contains(">80%"));
    assert!(doc.contains(">95%"));
    assert!(doc.contains(">90%"));
    assert!(doc.contains("30s"));
    assert!(doc.contains("10s"));

    assert!(doc.contains("persistence_write_actor_reports_deterministic_queue_overflow"));
    assert!(doc.contains("persistence_queue_overflow_maps_to_explicit_status_and_code"));
    assert!(doc.contains("replay_backpressure_timeout_maps_to_explicit_status_and_code"));
}

#[test]
fn operator_runbook_links_phase02_persistence_queue_backpressure_doc() {
    let runbook =
        fs::read_to_string("docs/operator-runbook.md").expect("operator runbook should exist");

    assert!(runbook.contains("## Phase 02 Persistence Runbook Link"));
    assert!(runbook.contains("docs/persistence-queue-backpressure-table.md"));
    assert!(runbook.contains("docs/phase02-commit-policy-benchmark.md"));
    assert!(runbook.contains("docs/replay-cap-operations.md"));
    assert!(runbook.contains("docs/transport-parity-contract.md"));
    assert!(runbook.contains("docs/transport-golden-trace-conformance.md"));
}

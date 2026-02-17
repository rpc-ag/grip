use std::fs;

#[test]
fn spawn_instrumentation_doc_covers_phase_03_enforcement_contract() {
    let doc = fs::read_to_string("docs/spawn-instrumentation.md")
        .expect("spawn instrumentation doc should exist");

    assert!(doc.contains("# Spawn Instrumentation Wrapper (MVP)"));
    assert!(doc.contains("Phase 03 enforcement"));
    assert!(doc.contains("persistence_write_actor"));
    assert!(doc.contains("persistence_replay_stream"));
    assert!(doc.contains("edge_http_server"));
    assert!(doc.contains("task_name"));
    assert!(doc.contains("parent_id"));
    assert!(doc.contains("runtime_task` span creation is centralized"));
    assert!(doc.contains("tracing_validator_rejects_runtime_task_missing_parent_id"));
    assert!(doc.contains("tracing_validator_rejects_runtime_task_missing_task_name"));
    assert!(doc.contains("--test spawn_instrumentation"));
}

use std::fs;

#[test]
fn phase01_runtime_foundation_core_doc_covers_tasks_84_through_89_and_runner() {
    let doc = fs::read_to_string("docs/phase01-runtime-foundation-core.md")
        .expect("phase01 runtime foundation core doc should exist");

    assert!(doc.contains("# Phase 01 Runtime Foundation Core Closure"));
    assert!(doc.contains("`84`"));
    assert!(doc.contains("`85`"));
    assert!(doc.contains("`86`"));
    assert!(doc.contains("`87`"));
    assert!(doc.contains("`88`"));
    assert!(doc.contains("`89`"));
    assert!(doc.contains("domain::id::tests"));
    assert!(doc.contains("runtime::actor_graph::tests::core_workers_compile_against_actor_trait"));
    assert!(doc.contains("typestate_api"));
    assert!(doc.contains("error_taxonomy"));
    assert!(doc.contains("operator_error_snapshot"));
    assert!(doc.contains("actor_skeleton_graph"));
    assert!(doc.contains("actor_overflow"));
    assert!(doc.contains("overload_response_mapping"));
    assert!(doc.contains("shutdown_coordinator"));
    assert!(doc.contains("scripts/phase01-runtime-foundation-core-check.sh"));
}

use std::fs;

#[test]
fn phase01_correctness_testing_core_doc_covers_tasks_101_through_106_and_runner() {
    let doc = fs::read_to_string("docs/phase01-correctness-testing-core.md")
        .expect("phase01 correctness testing core doc should exist");

    assert!(doc.contains("# Phase 01 Correctness Testing Core Closure"));
    assert!(doc.contains("`101`"));
    assert!(doc.contains("`102`"));
    assert!(doc.contains("`103`"));
    assert!(doc.contains("`104`"));
    assert!(doc.contains("`105`"));
    assert!(doc.contains("`106`"));
    assert!(doc.contains("domain::connection_fsm::tests"));
    assert!(doc.contains("spawn_instrumentation"));
    assert!(doc.contains("scripts/phase01-correctness-testing-core-check.sh"));
}

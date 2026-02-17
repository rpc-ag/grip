use std::fs;

#[test]
fn phase01_definition_of_done_core_doc_covers_definition_of_done_contract_and_runner() {
    let doc = fs::read_to_string("docs/phase01-definition-of-done-core.md")
        .expect("phase01 definition-of-done core doc should exist");

    assert!(doc.contains("# Phase 01 Definition of Done Core Closure"));
    assert!(doc.contains("no `.unwrap()`/`.expect()`"));
    assert!(doc.contains("Actor` trait"));
    assert!(doc.contains("mailbox mode transitions"));
    assert!(doc.contains("shutdown"));
    assert!(doc.contains("spawn instrumentation"));
    assert!(doc.contains("resource-budget"));
    assert!(doc.contains("saturation"));
    assert!(doc.contains("rustfmt"));
    assert!(doc.contains("clippy"));
    assert!(doc.contains("scripts/phase01-definition-of-done-core-check.sh"));
}

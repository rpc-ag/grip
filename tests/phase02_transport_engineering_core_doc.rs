use std::fs;

#[test]
fn phase02_transport_engineering_core_doc_covers_tasks_91_through_95_and_runner() {
    let doc = fs::read_to_string("docs/phase02-transport-engineering-core.md")
        .expect("phase02 transport engineering core doc should exist");

    assert!(doc.contains("# Phase 02 Transport Engineering Core Closure"));
    assert!(doc.contains("`91`"));
    assert!(doc.contains("`92`"));
    assert!(doc.contains("`93`"));
    assert!(doc.contains("`94`"));
    assert!(doc.contains("`95`"));
    assert!(doc.contains("single_frame"));
    assert!(doc.contains("reused_stream"));
    assert!(doc.contains("multi_stream"));
    assert!(doc.contains("reconnect::tests"));
    assert!(doc.contains("scripts/phase02-transport-engineering-core-check.sh"));
}

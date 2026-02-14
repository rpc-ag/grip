use std::fs;

#[test]
fn tracing_boundary_spans_doc_describes_required_fields_and_verification() {
    let doc = fs::read_to_string("docs/tracing-boundary-spans.md")
        .expect("tracing boundary spans doc should exist");

    assert!(doc.contains("# Tracing Boundary Spans (Phase 03)"));
    assert!(doc.contains("transport"));
    assert!(doc.contains("decode"));
    assert!(doc.contains("persistence"));
    assert!(doc.contains("replay"));
    assert!(doc.contains("transport_boundary"));
    assert!(doc.contains("decode_boundary"));
    assert!(doc.contains("persistence_boundary"));
    assert!(doc.contains("replay_boundary"));
    assert!(doc.contains("boundary"));
    assert!(doc.contains("component"));
    assert!(doc.contains("operation"));
    assert!(doc.contains("parent_id"));
    assert!(doc.contains("tests/tracing_boundary_spans.rs"));
    assert!(doc.contains(
        "cargo test --test tracing_boundary_spans --test tracing_boundary_spans_doc -- --test-threads=1"
    ));
}

use std::fs;

#[test]
fn phase02_transport_golden_trace_doc_covers_method_and_diff_policy() {
    let doc = fs::read_to_string("docs/transport-golden-trace-conformance.md")
        .expect("phase02 transport golden-trace conformance doc should exist");

    assert!(doc.contains("# Transport Golden-Trace Conformance (Phase 02)"));
    assert!(doc.contains("single_frame"));
    assert!(doc.contains("reused_stream"));
    assert!(doc.contains("multi_stream"));
    assert!(doc.contains("Conformance method"));
    assert!(doc.contains("trace_quic == trace_ws"));
    assert!(doc.contains("Accepted diff policy"));
    assert!(doc.contains("No differences are accepted"));
    assert!(doc.contains("release-blocking"));
    assert!(doc.contains("conformance_suite_produces_identical_canonical_traces_for_quic_and_ws"));
    assert!(doc.contains("cargo test --test transport_adapter_parity_conformance"));
}

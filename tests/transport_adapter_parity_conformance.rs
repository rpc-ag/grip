use grip::transport::adapter::TransportAdapterKind;
use grip::transport::build_transport_adapter;
use grip::transport::conformance::{run_canonical_trace_case, CanonicalTraceCase};
use std::fs;

#[tokio::test(flavor = "current_thread")]
async fn conformance_suite_produces_identical_canonical_traces_for_quic_and_ws() {
    for case in CanonicalTraceCase::ALL {
        let mut quic = build_transport_adapter(TransportAdapterKind::Quic);
        let quic_trace = run_canonical_trace_case(quic.as_mut(), case)
            .await
            .expect("QUIC adapter should satisfy canonical trace case");

        let mut ws = build_transport_adapter(TransportAdapterKind::WebSocket);
        let ws_trace = run_canonical_trace_case(ws.as_mut(), case)
            .await
            .expect("WS adapter should satisfy canonical trace case");
        let expected = case.expected_events();

        assert_eq!(
            quic_trace,
            expected,
            "QUIC canonical trace mismatch for case {}",
            case.name()
        );
        assert_eq!(
            ws_trace,
            expected,
            "WS canonical trace mismatch for case {}",
            case.name()
        );
        assert_eq!(
            quic_trace,
            ws_trace,
            "adapter parity mismatch for canonical trace case {}",
            case.name()
        );
    }
}

#[test]
fn conformance_suite_references_transport_parity_contract_document() {
    let doc = fs::read_to_string("docs/transport-parity-contract.md")
        .expect("transport parity contract doc should exist");

    assert!(doc.contains("# Transport Adapter Parity Contract (Phase 02)"));
    assert!(doc.contains("Canonical parity invariants"));
    assert!(doc.contains("single_frame"));
    assert!(doc.contains("reused_stream"));
    assert!(doc.contains("multi_stream"));
    assert!(doc.contains("TransportAdapterError::NoPendingEvent"));
    assert!(doc.contains("conformance_suite_produces_identical_canonical_traces_for_quic_and_ws"));
    assert!(doc.contains("conformance_harness_produces_parity_trace_for_quic_and_ws"));
    assert!(doc.contains("docs/transport-golden-trace-conformance.md"));
}

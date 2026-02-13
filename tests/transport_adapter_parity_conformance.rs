use grip::transport::adapter::{
    CloseReason, TransportAdapterError, TransportAdapterKind, TransportEvent, TransportFrame,
    TransportTarget,
};
use grip::transport::build_transport_adapter;
use std::fs;

#[derive(Debug, Clone, Copy)]
enum CanonicalTraceCase {
    SingleFrame,
    ReusedStream,
    MultiStream,
}

impl CanonicalTraceCase {
    fn name(self) -> &'static str {
        match self {
            Self::SingleFrame => "single_frame",
            Self::ReusedStream => "reused_stream",
            Self::MultiStream => "multi_stream",
        }
    }

    fn expected_events(self) -> Vec<TransportEvent> {
        let mut events = vec![TransportEvent::Connected {
            authority: "127.0.0.1:443".to_string(),
        }];

        match self {
            Self::SingleFrame => {
                events.push(TransportEvent::Frame(TransportFrame::new(
                    1,
                    b"ping".to_vec(),
                )));
            }
            Self::ReusedStream => {
                events.push(TransportEvent::Frame(TransportFrame::new(
                    7,
                    b"first-frame".to_vec(),
                )));
                events.push(TransportEvent::Frame(TransportFrame::new(
                    7,
                    b"second-frame".to_vec(),
                )));
            }
            Self::MultiStream => {
                events.push(TransportEvent::Frame(TransportFrame::new(
                    1,
                    b"ping".to_vec(),
                )));
                events.push(TransportEvent::Frame(TransportFrame::new(
                    2,
                    b"pong".to_vec(),
                )));
            }
        }

        events.push(TransportEvent::Closed(CloseReason::Graceful));
        events
    }
}

async fn run_trace_case(
    kind: TransportAdapterKind,
    case: CanonicalTraceCase,
) -> Result<Vec<TransportEvent>, TransportAdapterError> {
    let mut adapter = build_transport_adapter(kind);
    let target = TransportTarget::try_new("127.0.0.1:443")?;
    adapter.connect(target).await?;

    let mut observed = vec![adapter.recv().await?];
    match case {
        CanonicalTraceCase::SingleFrame => {
            adapter
                .send(TransportFrame::new(1, b"ping".to_vec()))
                .await?;
            observed.push(adapter.recv().await?);
        }
        CanonicalTraceCase::ReusedStream => {
            adapter
                .send(TransportFrame::new(7, b"first-frame".to_vec()))
                .await?;
            observed.push(adapter.recv().await?);
            adapter
                .send(TransportFrame::new(7, b"second-frame".to_vec()))
                .await?;
            observed.push(adapter.recv().await?);
        }
        CanonicalTraceCase::MultiStream => {
            adapter
                .send(TransportFrame::new(1, b"ping".to_vec()))
                .await?;
            observed.push(adapter.recv().await?);
            adapter
                .send(TransportFrame::new(2, b"pong".to_vec()))
                .await?;
            observed.push(adapter.recv().await?);
        }
    }

    adapter.close(CloseReason::Graceful).await?;
    observed.push(adapter.recv().await?);
    Ok(observed)
}

#[tokio::test(flavor = "current_thread")]
async fn conformance_suite_produces_identical_canonical_traces_for_quic_and_ws() {
    for case in [
        CanonicalTraceCase::SingleFrame,
        CanonicalTraceCase::ReusedStream,
        CanonicalTraceCase::MultiStream,
    ] {
        let quic_trace = run_trace_case(TransportAdapterKind::Quic, case)
            .await
            .expect("QUIC adapter should satisfy canonical trace case");
        let ws_trace = run_trace_case(TransportAdapterKind::WebSocket, case)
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
    assert!(doc.contains(
        "conformance_suite_produces_identical_canonical_traces_for_quic_and_ws"
    ));
    assert!(doc.contains("conformance_harness_produces_parity_trace_for_quic_and_ws"));
}

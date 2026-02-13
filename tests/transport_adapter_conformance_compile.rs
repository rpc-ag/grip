use grip::transport::adapter::{
    CloseReason, TransportAdapter, TransportAdapterError, TransportAdapterKind, TransportEvent,
    TransportFrame,
};
use grip::transport::conformance::run_canonical_trace;
use grip::transport::quic::QuicTransportAdapter;
use grip::transport::ws::WsTransportAdapter;
use grip::transport::build_transport_adapter;

fn assert_adapter_contract_impl<A: TransportAdapter>() {}

#[test]
fn transport_adapter_contract_compiles_for_quic_and_ws() {
    assert_adapter_contract_impl::<QuicTransportAdapter>();
    assert_adapter_contract_impl::<WsTransportAdapter>();
}

#[tokio::test(flavor = "current_thread")]
async fn conformance_harness_produces_parity_trace_for_quic_and_ws() {
    let mut quic = QuicTransportAdapter::default();
    let quic_trace = run_canonical_trace(&mut quic)
        .await
        .expect("QUIC adapter should satisfy canonical trace");

    let mut ws = WsTransportAdapter::default();
    let ws_trace = run_canonical_trace(&mut ws)
        .await
        .expect("WS adapter should satisfy canonical trace");

    let expected = vec![
        TransportEvent::Connected {
            authority: "127.0.0.1:443".to_string(),
        },
        TransportEvent::Frame(TransportFrame::new(1, b"ping".to_vec())),
        TransportEvent::Closed(CloseReason::Graceful),
    ];

    assert_eq!(quic_trace, expected);
    assert_eq!(ws_trace, expected);
}

#[tokio::test(flavor = "current_thread")]
async fn adapter_wiring_factory_compiles_with_shared_conformance_harness() {
    for kind in [TransportAdapterKind::Quic, TransportAdapterKind::WebSocket] {
        let mut adapter = build_transport_adapter(kind);
        let trace = run_canonical_trace(adapter.as_mut())
            .await
            .expect("factory-wired adapter should satisfy canonical trace");
        assert_eq!(trace.len(), 3, "expected canonical trace length");
    }
}

#[tokio::test(flavor = "current_thread")]
async fn adapters_expose_consistent_error_for_recv_without_events() {
    for kind in [TransportAdapterKind::Quic, TransportAdapterKind::WebSocket] {
        let mut adapter = build_transport_adapter(kind);
        let err = adapter
            .recv()
            .await
            .expect_err("empty adapter should report no pending event");
        assert_eq!(err, TransportAdapterError::NoPendingEvent);
    }
}

use grip::introspection::decode::{decode_frame, DecodeErrorClass, DecodeLimits, EncodedFrame};
use grip::metrics::runtime_metrics;
use grip::transport::adapter::{
    CloseReason, TransportAdapterKind, TransportEvent, TransportFrame, TransportTarget,
};
use grip::transport::build_transport_adapter;
use grip::transport::metadata::{encode_data_plane_header, DataPlaneHeader};

#[tokio::test(flavor = "current_thread")]
async fn introspection_failure_isolation_keeps_data_plane_flow_running() {
    for kind in [TransportAdapterKind::Quic, TransportAdapterKind::WebSocket] {
        assert_failure_isolated(kind).await;
    }
}

async fn assert_failure_isolated(kind: TransportAdapterKind) {
    let before = runtime_metrics().render_prometheus();
    let before_decode_malformed = metric_value(&before, "grip_decode_error_malformed_total");
    let (connect_metric, send_metric, recv_metric) = transport_metric_names(kind);
    let before_connect = metric_value(&before, connect_metric);
    let before_send = metric_value(&before, send_metric);
    let before_recv = metric_value(&before, recv_metric);

    let malformed_payload = b"decode-will-fail".to_vec();
    let malformed_header = DataPlaneHeader::new(91, malformed_payload.len() + 1)
        .expect("malformed header fixture should be constructible");
    let malformed_metadata =
        encode_data_plane_header(&malformed_header).expect("header encoding should succeed");

    let err = decode_frame(
        EncodedFrame::new(&malformed_metadata, &malformed_payload),
        DecodeLimits::new(1024),
    )
    .expect_err("introspection decode should fail for mismatched payload length");
    assert_eq!(err.class(), DecodeErrorClass::Malformed);

    let mut adapter = build_transport_adapter(kind);
    let target = TransportTarget::try_new("127.0.0.1:443").expect("target should be valid");
    adapter
        .connect(target)
        .await
        .expect("transport connect should still succeed after introspection failure");

    let connected = adapter
        .recv()
        .await
        .expect("connect event should be emitted after introspection failure");
    assert!(
        matches!(connected, TransportEvent::Connected { .. }),
        "transport should produce connected event even when introspection decode fails"
    );

    let payload = b"data-plane-still-open".to_vec();
    adapter
        .send(TransportFrame::new(91, payload.clone()))
        .await
        .expect("transport send should still succeed after introspection failure");

    let frame_event = adapter
        .recv()
        .await
        .expect("frame event should be emitted after send");
    assert_eq!(
        frame_event,
        TransportEvent::Frame(TransportFrame::new(91, payload)),
        "data-plane frame flow should continue while introspection is degraded"
    );

    adapter
        .close(CloseReason::Graceful)
        .await
        .expect("transport close should succeed");
    let closed = adapter
        .recv()
        .await
        .expect("close event should be emitted after close");
    assert_eq!(closed, TransportEvent::Closed(CloseReason::Graceful));

    let after = runtime_metrics().render_prometheus();
    assert!(
        metric_value(&after, "grip_decode_error_malformed_total") > before_decode_malformed,
        "malformed decode metric must increase as degraded introspection signal"
    );
    assert!(
        metric_value(&after, connect_metric) > before_connect,
        "transport connect metric must increase to prove data-plane continuity"
    );
    assert!(
        metric_value(&after, send_metric) > before_send,
        "transport send metric must increase to prove data-plane continuity"
    );
    assert!(
        metric_value(&after, recv_metric) > before_recv,
        "transport recv metric must increase to prove data-plane continuity"
    );
}

fn transport_metric_names(
    kind: TransportAdapterKind,
) -> (&'static str, &'static str, &'static str) {
    match kind {
        TransportAdapterKind::Quic => (
            "grip_transport_quic_connect_total",
            "grip_transport_quic_send_total",
            "grip_transport_quic_recv_total",
        ),
        TransportAdapterKind::WebSocket => (
            "grip_transport_ws_connect_total",
            "grip_transport_ws_send_total",
            "grip_transport_ws_recv_total",
        ),
    }
}

fn metric_value(metrics: &str, metric_name: &str) -> u64 {
    metrics
        .lines()
        .find_map(|line| {
            let mut parts = line.split_whitespace();
            match (parts.next(), parts.next()) {
                (Some(name), Some(value)) if name == metric_name => value.parse::<u64>().ok(),
                _ => None,
            }
        })
        .unwrap_or_else(|| panic!("metric value for {metric_name} should be present"))
}

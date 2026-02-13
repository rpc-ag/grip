use axum::body::{to_bytes, Body};
use axum::http::{Method, Request, StatusCode};
use axum::routing::get;
use grip::metrics::metrics_handler;
use grip::persistence::{CommitPolicy, CommitRequest, PersistenceWriteHandle, ReplayRequest};
use grip::transport::adapter::{TransportAdapter, TransportFrame, TransportTarget};
use grip::transport::quic::QuicTransportAdapter;
use grip::transport::ws::WsTransportAdapter;
use tower::ServiceExt;

#[tokio::test]
async fn metrics_endpoint_exposes_transport_and_persistence_counters() {
    let target = TransportTarget::try_new("127.0.0.1:443").expect("target should be valid");

    let mut quic = QuicTransportAdapter::default();
    quic.connect(target.clone())
        .await
        .expect("quic connect should succeed");
    let _ = quic
        .recv()
        .await
        .expect("quic connected event should exist");
    quic.send(TransportFrame::new(1, b"quic-metrics".to_vec()))
        .await
        .expect("quic send should succeed");
    let _ = quic.recv().await.expect("quic frame event should exist");

    let mut ws = WsTransportAdapter::default();
    ws.connect(target).await.expect("ws connect should succeed");
    let _ = ws.recv().await.expect("ws connected event should exist");
    ws.send(TransportFrame::new(1, b"ws-metrics".to_vec()))
        .await
        .expect("ws send should succeed");
    let _ = ws.recv().await.expect("ws frame event should exist");

    let handle = PersistenceWriteHandle::start(8, CommitPolicy::default())
        .expect("persistence write actor should start");
    let _ = handle
        .commit(CommitRequest::new(9, b"persisted".to_vec()))
        .await
        .expect("commit should succeed");
    let mut replay_stream = handle
        .start_replay_stream(ReplayRequest::default())
        .await
        .expect("replay stream should start");
    while replay_stream.recv().await.is_some() {}
    let replay_metrics = replay_stream
        .await_metrics()
        .await
        .expect("replay metrics should be available");
    assert!(
        replay_metrics.emitted_chunks >= 1,
        "replay stream should emit at least one chunk for metrics smoke"
    );
    handle
        .shutdown()
        .await
        .expect("persistence write actor should shut down cleanly");

    let app = axum::Router::new().route("/metrics", get(metrics_handler));
    let response = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/metrics")
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("metrics handler should return response");

    assert_eq!(response.status(), StatusCode::OK);
    let body = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("response body should be readable");
    let metrics = String::from_utf8(body.to_vec()).expect("metrics body should be utf8");

    for metric_name in [
        "grip_transport_quic_connect_total",
        "grip_transport_quic_send_total",
        "grip_transport_quic_recv_total",
        "grip_transport_ws_connect_total",
        "grip_transport_ws_send_total",
        "grip_transport_ws_recv_total",
        "grip_persistence_commit_total",
        "grip_persistence_queue_overflow_total",
        "grip_persistence_replay_started_total",
        "grip_persistence_replay_timeout_total",
    ] {
        assert!(
            metrics.contains(metric_name),
            "metrics output should contain {metric_name}"
        );
    }

    assert!(metric_value(&metrics, "grip_transport_quic_connect_total") >= 1);
    assert!(metric_value(&metrics, "grip_transport_quic_send_total") >= 1);
    assert!(metric_value(&metrics, "grip_transport_quic_recv_total") >= 2);
    assert!(metric_value(&metrics, "grip_transport_ws_connect_total") >= 1);
    assert!(metric_value(&metrics, "grip_transport_ws_send_total") >= 1);
    assert!(metric_value(&metrics, "grip_transport_ws_recv_total") >= 2);
    assert!(metric_value(&metrics, "grip_persistence_commit_total") >= 1);
    assert!(metric_value(&metrics, "grip_persistence_replay_started_total") >= 1);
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

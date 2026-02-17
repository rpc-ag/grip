use axum::body::{to_bytes, Body};
use axum::http::{Method, Request, StatusCode};
use axum::routing::get;
use grip::metrics::latency_attribution::{
    LATENCY_ATTRIBUTION_HISTOGRAM_METRIC, LATENCY_ATTRIBUTION_P99_METRIC,
};
use grip::metrics::metrics_handler;
use grip::metrics::persistence_latency::{
    PERSISTENCE_COMMIT_LATENCY_HISTOGRAM_METRIC, PERSISTENCE_COMMIT_LATENCY_P95_METRIC,
    PERSISTENCE_COMMIT_LATENCY_P99_METRIC, PERSISTENCE_REPLAY_FIRST_BYTE_LATENCY_HISTOGRAM_METRIC,
    PERSISTENCE_REPLAY_FIRST_BYTE_LATENCY_P95_METRIC,
    PERSISTENCE_REPLAY_FIRST_BYTE_LATENCY_P99_METRIC,
};
use grip::persistence::{CommitPolicy, CommitRequest, PersistenceWriteHandle, ReplayRequest};
use grip::reconnect::{ReconnectState, ReconnectTracker};
use grip::transport::adapter::{TransportAdapter, TransportFrame, TransportTarget};
use grip::transport::quic::QuicTransportAdapter;
use grip::transport::ws::WsTransportAdapter;
use tower::ServiceExt;

#[tokio::test]
async fn metrics_endpoint_exposes_transport_and_persistence_counters() {
    let before = scrape_metrics().await;
    let before_quic_drop = metric_value(&before, "grip_transport_quic_drop_total");
    let before_ws_drop = metric_value(&before, "grip_transport_ws_drop_total");
    let before_retry = metric_value(&before, "grip_reconnect_retry_total");
    let before_overflow = metric_value(&before, "grip_persistence_queue_overflow_total");
    let before_latency_total_count = metric_value_with_labels(
        &before,
        "grip_introspection_latency_attribution_ms_count",
        r#"latency_stage="total""#,
    );
    let before_commit_latency_count = metric_value(
        &before,
        &format!("{PERSISTENCE_COMMIT_LATENCY_HISTOGRAM_METRIC}_count"),
    );
    let before_replay_start_to_first_byte_latency_count = metric_value(
        &before,
        &format!("{PERSISTENCE_REPLAY_FIRST_BYTE_LATENCY_HISTOGRAM_METRIC}_count"),
    );

    let mut reconnect_tracker = ReconnectTracker::new(0xCAFE_BABE);
    assert!(matches!(
        reconnect_tracker.on_failure("dial timeout"),
        ReconnectState::Retrying(_)
    ));
    assert!(matches!(
        reconnect_tracker.on_failure("packet loss burst"),
        ReconnectState::Retrying(_)
    ));
    reconnect_tracker.on_success();

    let target = TransportTarget::try_new("127.0.0.1:443").expect("target should be valid");

    let mut quic = QuicTransportAdapter::default();
    let quic_drop = quic
        .send(TransportFrame::new(9, b"drop-before-connect".to_vec()))
        .await
        .expect_err("send without connect should be counted as drop");
    assert!(
        quic_drop.to_string().contains("not connected"),
        "unexpected quic drop error: {quic_drop}"
    );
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
    let ws_drop = ws
        .send(TransportFrame::new(8, b"drop-before-connect".to_vec()))
        .await
        .expect_err("send without connect should be counted as drop");
    assert!(
        ws_drop.to_string().contains("not connected"),
        "unexpected ws drop error: {ws_drop}"
    );
    ws.connect(target).await.expect("ws connect should succeed");
    let _ = ws.recv().await.expect("ws connected event should exist");
    ws.send(TransportFrame::new(1, b"ws-metrics".to_vec()))
        .await
        .expect("ws send should succeed");
    let _ = ws.recv().await.expect("ws frame event should exist");

    let handle = PersistenceWriteHandle::start(1, CommitPolicy::default())
        .expect("persistence write actor should start");
    let pending = handle
        .try_enqueue_commit(CommitRequest::new(7, b"queued".to_vec()))
        .expect("first enqueue should succeed");
    let overflow = handle
        .try_enqueue_commit(CommitRequest::new(8, b"overflow".to_vec()))
        .expect_err("second enqueue at capacity should overflow");
    assert!(
        overflow.to_string().contains("queue overflow"),
        "unexpected overflow error: {overflow}"
    );
    let _ = pending
        .await
        .expect("pending commit should resolve")
        .expect("queued commit should persist");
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

    let metrics = scrape_metrics().await;

    for metric_name in [
        "grip_transport_quic_connect_total",
        "grip_transport_quic_send_total",
        "grip_transport_quic_recv_total",
        "grip_transport_quic_drop_total",
        "grip_transport_ws_connect_total",
        "grip_transport_ws_send_total",
        "grip_transport_ws_recv_total",
        "grip_transport_ws_drop_total",
        "grip_persistence_commit_total",
        "grip_persistence_queue_depth",
        "grip_persistence_queue_depth_peak",
        "grip_persistence_queue_overflow_total",
        "grip_persistence_replay_started_total",
        "grip_persistence_replay_timeout_total",
        "grip_reconnect_retry_total",
        "grip_reconnect_needs_attention_total",
    ] {
        assert!(
            metrics.contains(metric_name),
            "metrics output should contain {metric_name}"
        );
    }
    assert!(metrics.contains(LATENCY_ATTRIBUTION_HISTOGRAM_METRIC));
    assert!(metrics.contains(LATENCY_ATTRIBUTION_P99_METRIC));
    assert!(metrics.contains(PERSISTENCE_COMMIT_LATENCY_HISTOGRAM_METRIC));
    assert!(metrics.contains(PERSISTENCE_COMMIT_LATENCY_P95_METRIC));
    assert!(metrics.contains(PERSISTENCE_COMMIT_LATENCY_P99_METRIC));
    assert!(metrics.contains(PERSISTENCE_REPLAY_FIRST_BYTE_LATENCY_HISTOGRAM_METRIC));
    assert!(metrics.contains(PERSISTENCE_REPLAY_FIRST_BYTE_LATENCY_P95_METRIC));
    assert!(metrics.contains(PERSISTENCE_REPLAY_FIRST_BYTE_LATENCY_P99_METRIC));
    assert!(metrics.contains(r#"latency_stage="queue""#));
    assert!(metrics.contains(r#"latency_stage="total""#));
    assert!(metrics.contains(r#"le="+Inf""#));

    assert!(metric_value(&metrics, "grip_transport_quic_connect_total") >= 1);
    assert!(metric_value(&metrics, "grip_transport_quic_send_total") >= 1);
    assert!(metric_value(&metrics, "grip_transport_quic_recv_total") >= 2);
    assert!(metric_value(&metrics, "grip_transport_quic_drop_total") > before_quic_drop);
    assert!(metric_value(&metrics, "grip_transport_ws_connect_total") >= 1);
    assert!(metric_value(&metrics, "grip_transport_ws_send_total") >= 1);
    assert!(metric_value(&metrics, "grip_transport_ws_recv_total") >= 2);
    assert!(metric_value(&metrics, "grip_transport_ws_drop_total") > before_ws_drop);
    assert!(metric_value(&metrics, "grip_persistence_commit_total") >= 1);
    assert!(metric_value(&metrics, "grip_persistence_queue_depth_peak") >= 1);
    assert!(
        metric_value(&metrics, "grip_persistence_queue_overflow_total") > before_overflow,
        "overflow counter should increase when queue is saturated"
    );
    assert!(metric_value(&metrics, "grip_persistence_replay_started_total") >= 1);
    assert!(
        metric_value(&metrics, "grip_reconnect_retry_total") > before_retry,
        "retry counter should increase when reconnect transitions to retrying"
    );
    assert!(
        metric_value_with_labels(
            &metrics,
            "grip_introspection_latency_attribution_ms_count",
            r#"latency_stage="total""#
        ) > before_latency_total_count,
        "latency histogram total count should increase after replay stream sample"
    );
    assert!(
        metric_value(
            &metrics,
            &format!("{PERSISTENCE_COMMIT_LATENCY_HISTOGRAM_METRIC}_count")
        ) > before_commit_latency_count,
        "commit latency histogram count should increase after commit operations"
    );
    assert!(
        metric_value(
            &metrics,
            &format!("{PERSISTENCE_REPLAY_FIRST_BYTE_LATENCY_HISTOGRAM_METRIC}_count")
        ) > before_replay_start_to_first_byte_latency_count,
        "replay first-byte latency histogram count should increase after replay stream delivery"
    );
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

fn metric_value_with_labels(metrics: &str, metric_name: &str, labels: &str) -> u64 {
    let prefix = format!("{metric_name}{{{labels}}}");
    metrics
        .lines()
        .find_map(|line| {
            let mut parts = line.split_whitespace();
            match (parts.next(), parts.next()) {
                (Some(name), Some(value)) if name == prefix => value.parse::<u64>().ok(),
                _ => None,
            }
        })
        .unwrap_or_else(|| panic!("metric value for {prefix} should be present"))
}

async fn scrape_metrics() -> String {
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
    String::from_utf8(body.to_vec()).expect("metrics body should be utf8")
}

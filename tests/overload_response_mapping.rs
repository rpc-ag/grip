use axum::body::to_bytes;
use axum::response::IntoResponse;
use grip::ingress::{IngressOverload, INGRESS_OVERLOAD_CODE};
use grip::overload::OverloadBoundary;
use grip::persistence::{
    CommitPolicy, CommitRequest, PersistenceError, PersistenceWriteHandle, ReplayRequest,
    DEFAULT_WRITE_QUEUE_CAPACITY,
};
use std::time::Duration;

#[tokio::test(flavor = "current_thread")]
async fn ingress_overload_maps_to_explicit_response_contract() {
    let response = IngressOverload::new("queue utilization >95% for 30s").into_response();
    assert_eq!(
        response.status(),
        axum::http::StatusCode::SERVICE_UNAVAILABLE
    );

    let body = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body should be readable");
    let json: serde_json::Value =
        serde_json::from_slice(&body).expect("response body should be valid JSON");

    assert_eq!(json["api_version"], "v1");
    assert_eq!(json["error"]["code"], INGRESS_OVERLOAD_CODE);
    assert_eq!(
        json["error"]["help"],
        "Ingress is saturated. Reduce request burst or retry with backoff."
    );
    assert!(json["error"]["message"]
        .as_str()
        .expect("message should be string")
        .contains("ingress overload"));
}

#[tokio::test(flavor = "current_thread")]
async fn persistence_queue_overflow_maps_to_explicit_status_and_code() {
    let handle = PersistenceWriteHandle::start(1, CommitPolicy::default())
        .expect("small queue capacity should be valid");

    let pending = handle
        .try_enqueue_commit(CommitRequest::new(1, b"queued".to_vec()))
        .expect("first enqueue should fit");

    let overflow = handle
        .try_enqueue_commit(CommitRequest::new(1, b"overflow".to_vec()))
        .expect_err("second enqueue should overflow");
    let mapping = overflow
        .overload_mapping()
        .expect("overflow should map to overload boundary");
    assert_eq!(mapping.boundary, OverloadBoundary::Persistence);
    assert_eq!(
        mapping.status_code,
        axum::http::StatusCode::TOO_MANY_REQUESTS
    );
    assert_eq!(mapping.error_code, "PERSISTENCE_QUEUE_OVERFLOW");

    let _ = pending
        .await
        .expect("pending commit response should arrive");
    handle
        .shutdown()
        .await
        .expect("shutdown should succeed after overflow assertion");
}

#[tokio::test(flavor = "current_thread")]
async fn replay_backpressure_timeout_maps_to_explicit_status_and_code() {
    let handle =
        PersistenceWriteHandle::start(DEFAULT_WRITE_QUEUE_CAPACITY, CommitPolicy::default())
            .expect("default persistence actor should start");

    for idx in 0..8 {
        handle
            .commit(CommitRequest::new(7, format!("payload-{idx}").into_bytes()))
            .await
            .expect("seed commit should succeed");
    }

    let mut stream = handle
        .start_replay_stream(ReplayRequest {
            start_commit_index: 1,
            max_items: 8,
            window_capacity: 1,
            chunk_send_timeout: Duration::from_millis(1),
        })
        .await
        .expect("replay stream should start");

    let metrics = stream
        .await_metrics()
        .await
        .expect("replay metrics should be available");
    assert!(metrics.timed_out);

    let mapping = metrics
        .overload_mapping()
        .expect("timed-out replay should map to overload boundary");
    assert_eq!(mapping.boundary, OverloadBoundary::Replay);
    assert_eq!(
        mapping.status_code,
        axum::http::StatusCode::SERVICE_UNAVAILABLE
    );
    assert_eq!(mapping.error_code, "REPLAY_BACKPRESSURE_TIMEOUT");

    stream.cancel();
    handle
        .shutdown()
        .await
        .expect("shutdown should succeed after replay timeout assertion");
}

#[tokio::test(flavor = "current_thread")]
async fn non_overload_paths_do_not_emit_overload_mappings() {
    assert!(PersistenceError::ActorStopped.overload_mapping().is_none());

    let handle =
        PersistenceWriteHandle::start(DEFAULT_WRITE_QUEUE_CAPACITY, CommitPolicy::default())
            .expect("default persistence actor should start");
    handle
        .commit(CommitRequest::new(12, b"ok".to_vec()))
        .await
        .expect("seed commit should succeed");

    let mut stream = handle
        .start_replay_stream(ReplayRequest {
            start_commit_index: 1,
            max_items: 1,
            window_capacity: 2,
            chunk_send_timeout: Duration::from_millis(50),
        })
        .await
        .expect("replay stream should start");

    let chunk = stream
        .recv()
        .await
        .expect("non-overloaded replay stream should produce chunk");
    assert_eq!(chunk.commit_index, 1);

    let metrics = stream
        .await_metrics()
        .await
        .expect("replay metrics should be available");
    assert!(!metrics.timed_out);
    assert!(metrics.overload_mapping().is_none());

    handle
        .shutdown()
        .await
        .expect("shutdown should succeed after non-overload assertions");
}

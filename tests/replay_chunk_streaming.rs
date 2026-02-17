use grip::persistence::{
    CommitPolicy, CommitRequest, PersistenceWriteHandle, ReplayRequest,
    DEFAULT_WRITE_QUEUE_CAPACITY, MAX_REPLAY_MAX_ITEMS, MAX_REPLAY_WINDOW_CAPACITY,
};
use std::time::Duration;

async fn seed_records(handle: &PersistenceWriteHandle, count: usize) {
    for idx in 1..=count {
        handle
            .commit(CommitRequest::new(
                (idx % 4) as u64 + 1,
                format!("payload-{idx}").into_bytes(),
            ))
            .await
            .expect("seed commit should succeed");
    }
}

#[tokio::test(flavor = "current_thread")]
async fn replay_stream_reports_first_byte_metric_and_chunk_order() {
    let handle =
        PersistenceWriteHandle::start(DEFAULT_WRITE_QUEUE_CAPACITY, CommitPolicy::default())
            .expect("default persistence actor should start");
    seed_records(&handle, 6).await;

    let mut stream = handle
        .start_replay_stream(ReplayRequest {
            start_commit_index: 2,
            max_items: 3,
            window_capacity: 2,
            chunk_send_timeout: Duration::from_millis(25),
        })
        .await
        .expect("replay stream should start");

    let mut observed = Vec::new();
    while let Some(chunk) = stream.recv().await {
        observed.push(chunk);
    }

    assert_eq!(observed.len(), 3);
    assert_eq!(observed[0].commit_index, 2);
    assert_eq!(observed[1].commit_index, 3);
    assert_eq!(observed[2].commit_index, 4);
    assert_eq!(observed[0].payload, b"payload-2".to_vec());

    let metrics = stream
        .await_metrics()
        .await
        .expect("replay metrics should be delivered");
    assert!(metrics.start_to_first_byte.is_some());
    assert_eq!(metrics.emitted_chunks, 3);
    assert!(!metrics.cancelled);
    assert!(!metrics.timed_out);

    handle
        .shutdown()
        .await
        .expect("shutdown should succeed after replay");
}

#[tokio::test(flavor = "current_thread")]
async fn replay_stream_enforces_bounded_memory_limits_per_request() {
    let handle =
        PersistenceWriteHandle::start(DEFAULT_WRITE_QUEUE_CAPACITY, CommitPolicy::default())
            .expect("default persistence actor should start");
    seed_records(&handle, MAX_REPLAY_MAX_ITEMS + 64).await;

    let mut stream = handle
        .start_replay_stream(ReplayRequest {
            start_commit_index: 1,
            max_items: usize::MAX,
            window_capacity: usize::MAX,
            chunk_send_timeout: Duration::from_millis(100),
        })
        .await
        .expect("replay stream should start with normalized bounds");

    assert_eq!(stream.max_items(), MAX_REPLAY_MAX_ITEMS);
    assert_eq!(stream.window_capacity(), MAX_REPLAY_WINDOW_CAPACITY);

    let mut chunk_count = 0usize;
    while stream.recv().await.is_some() {
        chunk_count += 1;
    }

    assert_eq!(chunk_count, MAX_REPLAY_MAX_ITEMS);

    let metrics = stream
        .await_metrics()
        .await
        .expect("replay metrics should be delivered");
    assert_eq!(metrics.emitted_chunks, MAX_REPLAY_MAX_ITEMS);
    assert!(!metrics.cancelled);
    assert!(!metrics.timed_out);

    handle
        .shutdown()
        .await
        .expect("shutdown should succeed after replay");
}

#[tokio::test(flavor = "current_thread")]
async fn replay_stream_cancellation_stops_further_chunk_delivery() {
    let handle =
        PersistenceWriteHandle::start(DEFAULT_WRITE_QUEUE_CAPACITY, CommitPolicy::default())
            .expect("default persistence actor should start");
    seed_records(&handle, 64).await;

    let mut stream = handle
        .start_replay_stream(ReplayRequest {
            start_commit_index: 1,
            max_items: 64,
            window_capacity: 1,
            chunk_send_timeout: Duration::from_millis(100),
        })
        .await
        .expect("replay stream should start");

    let first_chunk = stream
        .recv()
        .await
        .expect("first replay chunk should arrive");
    assert_eq!(first_chunk.commit_index, 1);

    stream.cancel();
    let metrics = stream
        .await_metrics()
        .await
        .expect("replay metrics should be delivered");
    assert!(metrics.cancelled);
    assert!(metrics.emitted_chunks >= 1);
    assert!(!metrics.timed_out);

    handle
        .shutdown()
        .await
        .expect("shutdown should succeed after cancellation");
}

#[tokio::test(flavor = "current_thread")]
async fn replay_stream_normalizes_low_request_bounds() {
    let handle =
        PersistenceWriteHandle::start(DEFAULT_WRITE_QUEUE_CAPACITY, CommitPolicy::default())
            .expect("default persistence actor should start");
    seed_records(&handle, 4).await;

    let mut stream = handle
        .start_replay_stream(ReplayRequest {
            start_commit_index: 0,
            max_items: 0,
            window_capacity: 0,
            chunk_send_timeout: Duration::ZERO,
        })
        .await
        .expect("replay stream should normalize low bounds");

    assert_eq!(stream.max_items(), 1);
    assert_eq!(stream.window_capacity(), 1);

    let chunk = stream
        .recv()
        .await
        .expect("normalized replay stream should emit first chunk");
    assert_eq!(chunk.commit_index, 1);
    assert_eq!(chunk.payload, b"payload-1".to_vec());

    let metrics = stream
        .await_metrics()
        .await
        .expect("replay metrics should be delivered");
    assert_eq!(metrics.emitted_chunks, 1);
    assert!(!metrics.cancelled);
    assert!(!metrics.timed_out);

    handle
        .shutdown()
        .await
        .expect("shutdown should succeed after normalized replay assertions");
}

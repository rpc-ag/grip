use grip::persistence::{
    CommitPolicy, CommitRequest, PersistenceWriteHandle, ReplayRequest,
    DEFAULT_WRITE_QUEUE_CAPACITY, MAX_REPLAY_MAX_ITEMS,
};
use std::time::Duration;

async fn seed_records(handle: &PersistenceWriteHandle, count: usize) {
    for idx in 1..=count {
        handle
            .commit(CommitRequest::new(
                (idx % 8) as u64 + 1,
                format!("replay-cap-payload-{idx}").into_bytes(),
            ))
            .await
            .expect("seed commit should succeed");
    }
}

#[tokio::test(flavor = "current_thread")]
async fn replay_cap_enforces_hard_max_length_and_start_index_normalization() {
    let handle =
        PersistenceWriteHandle::start(DEFAULT_WRITE_QUEUE_CAPACITY, CommitPolicy::default())
            .expect("default persistence actor should start");
    seed_records(&handle, MAX_REPLAY_MAX_ITEMS + 128).await;

    let mut stream = handle
        .start_replay_stream(ReplayRequest {
            start_commit_index: 0,
            max_items: usize::MAX,
            window_capacity: 8,
            chunk_send_timeout: Duration::from_millis(50),
        })
        .await
        .expect("replay stream should start with normalized bounds");

    assert_eq!(stream.max_items(), MAX_REPLAY_MAX_ITEMS);

    let first = stream
        .recv()
        .await
        .expect("replay stream should emit first chunk");
    assert_eq!(first.commit_index, 1);

    let mut chunk_count = 1usize;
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
        .expect("shutdown should succeed after replay-cap assertions");
}

#[tokio::test(flavor = "current_thread")]
async fn replay_cap_honors_client_window_backpressure_timeout() {
    let handle =
        PersistenceWriteHandle::start(DEFAULT_WRITE_QUEUE_CAPACITY, CommitPolicy::default())
            .expect("default persistence actor should start");
    seed_records(&handle, 16).await;

    let mut stream = handle
        .start_replay_stream(ReplayRequest {
            start_commit_index: 1,
            max_items: 16,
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
    assert!(metrics.emitted_chunks >= 1);
    assert!(metrics.overload_mapping().is_some());

    stream.cancel();
    handle
        .shutdown()
        .await
        .expect("shutdown should succeed after replay timeout assertions");
}

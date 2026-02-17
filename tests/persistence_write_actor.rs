use grip::persistence::{
    CommitPolicy, CommitRequest, FsyncMode, PersistenceError, PersistenceWriteHandle,
    DEFAULT_WRITE_QUEUE_CAPACITY,
};
use std::time::Duration;

#[tokio::test(flavor = "current_thread")]
async fn persistence_write_actor_commits_records_with_ordered_receipts() {
    let handle =
        PersistenceWriteHandle::start(DEFAULT_WRITE_QUEUE_CAPACITY, CommitPolicy::default())
            .expect("default persistence actor config should be valid");

    let first = handle
        .commit(CommitRequest::new(10, b"first".to_vec()))
        .await
        .expect("first commit should succeed");
    let second = handle
        .commit(CommitRequest::new(10, b"second".to_vec()))
        .await
        .expect("second commit should succeed");
    let third = handle
        .commit(CommitRequest::new(11, b"third".to_vec()))
        .await
        .expect("third commit should succeed");

    assert_eq!(first.commit_index, 1);
    assert_eq!(second.commit_index, 2);
    assert_eq!(third.commit_index, 3);
    assert_eq!(first.stream_id, 10);
    assert_eq!(third.stream_id, 11);
    assert_eq!(second.payload_len, "second".len());

    let committed = handle
        .committed_records()
        .await
        .expect("snapshot query should succeed");
    assert_eq!(committed.len(), 3);
    assert_eq!(committed[0].payload, b"first".to_vec());
    assert_eq!(committed[1].payload, b"second".to_vec());
    assert_eq!(committed[2].payload, b"third".to_vec());

    handle
        .shutdown()
        .await
        .expect("shutdown should succeed after commits");
}

#[tokio::test(flavor = "current_thread")]
async fn persistence_write_actor_reports_deterministic_queue_overflow() {
    let policy = CommitPolicy {
        max_batch_items: 1,
        max_batch_delay: Duration::from_millis(8),
        fsync_mode: FsyncMode::EveryBatch,
    };
    let handle =
        PersistenceWriteHandle::start(1, policy).expect("small queue capacity should be valid");

    let pending = handle
        .try_enqueue_commit(CommitRequest::new(22, b"queued".to_vec()))
        .expect("first enqueue should fit in queue");

    let overflow = handle
        .try_enqueue_commit(CommitRequest::new(22, b"overflow".to_vec()))
        .expect_err("second enqueue should overflow while queue is full");
    assert_eq!(overflow, PersistenceError::QueueOverflow { capacity: 1 });

    let receipt = pending
        .await
        .expect("actor should respond to pending commit")
        .expect("pending commit should be successful");
    assert_eq!(receipt.commit_index, 1);
    assert_eq!(receipt.payload_len, "queued".len());

    handle
        .shutdown()
        .await
        .expect("shutdown should succeed after overflow assertion");
}

#[tokio::test(flavor = "current_thread")]
async fn persistence_write_actor_normalizes_commit_policy_bounds() {
    let handle = PersistenceWriteHandle::start(
        DEFAULT_WRITE_QUEUE_CAPACITY,
        CommitPolicy {
            max_batch_items: 0,
            max_batch_delay: Duration::ZERO,
            fsync_mode: FsyncMode::EveryBatch,
        },
    )
    .expect("commit policy bounds should be normalized");

    let normalized = handle.commit_policy();
    assert_eq!(normalized.max_batch_items, 1);
    assert_eq!(normalized.max_batch_delay, Duration::from_millis(1));
    assert_eq!(normalized.fsync_mode, FsyncMode::EveryBatch);

    let receipt = handle
        .commit(CommitRequest::new(7, b"normalized-policy".to_vec()))
        .await
        .expect("commit should succeed after normalization");
    assert_eq!(receipt.commit_index, 1);
    assert_eq!(receipt.stream_id, 7);

    handle
        .shutdown()
        .await
        .expect("shutdown should succeed after normalization assertions");
}

#[test]
fn persistence_write_actor_rejects_zero_queue_capacity() {
    let err = PersistenceWriteHandle::start(0, CommitPolicy::default())
        .expect_err("zero queue capacity should be rejected");
    assert_eq!(
        err,
        PersistenceError::InvalidConfig {
            reason: "queue_capacity must be >= 1"
        }
    );
}

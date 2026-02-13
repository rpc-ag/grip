use grip::persistence::{
    CommitPolicy, CommitRequest, PersistenceRecoverySnapshot, PersistenceWriteHandle,
    ReplayRequest, DEFAULT_REPLAY_CHUNK_TIMEOUT, DEFAULT_WRITE_QUEUE_CAPACITY,
};

async fn collect_replay_payloads(
    handle: &PersistenceWriteHandle,
    start_commit_index: u64,
    max_items: usize,
) -> Vec<Vec<u8>> {
    let mut stream = handle
        .start_replay_stream(ReplayRequest {
            start_commit_index,
            max_items,
            window_capacity: 8,
            chunk_send_timeout: DEFAULT_REPLAY_CHUNK_TIMEOUT,
        })
        .await
        .expect("replay stream should start");

    let mut payloads = Vec::new();
    while let Some(chunk) = stream.recv().await {
        payloads.push(chunk.payload);
    }

    let metrics = stream
        .await_metrics()
        .await
        .expect("replay metrics should be available");
    assert!(!metrics.timed_out, "replay should not time out");
    payloads
}

#[tokio::test(flavor = "current_thread")]
async fn persistence_crash_recovery_restores_committed_records_and_replay_consistency() {
    let handle =
        PersistenceWriteHandle::start(DEFAULT_WRITE_QUEUE_CAPACITY, CommitPolicy::default())
            .expect("persistence actor should start");

    for index in 1..=6u64 {
        handle
            .commit(CommitRequest::new(
                10 + index,
                format!("payload-{index}").into_bytes(),
            ))
            .await
            .expect("seed commit should succeed");
    }

    let snapshot = handle
        .recovery_snapshot()
        .await
        .expect("recovery snapshot should be captured");
    let expected_records = snapshot.records.clone();
    handle.interrupt().await;

    let recovered = PersistenceWriteHandle::start_with_recovery_snapshot(
        DEFAULT_WRITE_QUEUE_CAPACITY,
        CommitPolicy::default(),
        snapshot,
    )
    .expect("recovered persistence actor should start");

    let committed = recovered
        .committed_records()
        .await
        .expect("recovered committed records should be readable");
    assert_eq!(committed, expected_records);

    let replay_payloads = collect_replay_payloads(&recovered, 1, expected_records.len()).await;
    let expected_payloads: Vec<Vec<u8>> = expected_records
        .iter()
        .map(|record| record.payload.clone())
        .collect();
    assert_eq!(replay_payloads, expected_payloads);

    recovered
        .shutdown()
        .await
        .expect("shutdown should succeed after recovery validation");
}

#[tokio::test(flavor = "current_thread")]
async fn persistence_crash_recovery_preserves_commit_index_progression() {
    let handle =
        PersistenceWriteHandle::start(DEFAULT_WRITE_QUEUE_CAPACITY, CommitPolicy::default())
            .expect("persistence actor should start");

    for index in 1..=3u64 {
        let receipt = handle
            .commit(CommitRequest::new(
                5,
                format!("before-crash-{index}").into_bytes(),
            ))
            .await
            .expect("seed commit should succeed");
        assert_eq!(receipt.commit_index, index);
    }

    let snapshot = handle
        .recovery_snapshot()
        .await
        .expect("recovery snapshot should be captured");
    handle.interrupt().await;

    let recovered = PersistenceWriteHandle::start_with_recovery_snapshot(
        DEFAULT_WRITE_QUEUE_CAPACITY,
        CommitPolicy::default(),
        PersistenceRecoverySnapshot {
            records: snapshot.records,
        },
    )
    .expect("recovered persistence actor should start");

    let receipt = recovered
        .commit(CommitRequest::new(5, b"after-crash".to_vec()))
        .await
        .expect("post-recovery commit should succeed");
    assert_eq!(receipt.commit_index, 4);

    let replay_payloads = collect_replay_payloads(&recovered, 1, 4).await;
    assert_eq!(replay_payloads.len(), 4);
    assert_eq!(replay_payloads[3], b"after-crash".to_vec());

    recovered
        .shutdown()
        .await
        .expect("shutdown should succeed after commit-index assertion");
}

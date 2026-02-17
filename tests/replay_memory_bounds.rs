use grip::persistence::{
    CommitPolicy, CommitRequest, PersistenceWriteHandle, ReplayRequest,
    DEFAULT_WRITE_QUEUE_CAPACITY, MAX_REPLAY_MAX_ITEMS, MAX_REPLAY_WINDOW_CAPACITY,
};
use std::process::Command;
use std::time::Duration;

const LARGE_STREAM_PAYLOAD_BYTES: usize = 8 * 1024;
const LARGE_STREAM_RECORDS: usize = MAX_REPLAY_MAX_ITEMS + 512;
const RSS_HEADROOM_KIB: u64 = 16 * 1024;

fn current_rss_kib() -> Option<u64> {
    let pid = std::process::id().to_string();
    let output = Command::new("ps")
        .args(["-o", "rss=", "-p", &pid])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }

    let stdout = String::from_utf8(output.stdout).ok()?;
    stdout.trim().parse::<u64>().ok()
}

#[tokio::test(flavor = "current_thread")]
async fn replay_large_stream_rss_stays_within_budget() {
    let handle =
        PersistenceWriteHandle::start(DEFAULT_WRITE_QUEUE_CAPACITY, CommitPolicy::default())
            .expect("default persistence actor should start");

    for idx in 0..LARGE_STREAM_RECORDS {
        let stream_id = (idx % 8) as u64 + 1;
        let payload = vec![(idx % 251) as u8; LARGE_STREAM_PAYLOAD_BYTES];
        handle
            .commit(CommitRequest::new(stream_id, payload))
            .await
            .expect("seed commit should succeed");
    }

    let rss_before_replay = current_rss_kib().expect("RSS reading should be available");

    let mut stream = handle
        .start_replay_stream(ReplayRequest {
            start_commit_index: 1,
            max_items: usize::MAX,
            window_capacity: usize::MAX,
            chunk_send_timeout: Duration::from_millis(100),
        })
        .await
        .expect("replay stream should start");

    assert_eq!(stream.max_items(), MAX_REPLAY_MAX_ITEMS);
    assert_eq!(stream.window_capacity(), MAX_REPLAY_WINDOW_CAPACITY);

    let mut chunk_count = 0usize;
    let mut rss_peak = rss_before_replay;
    while stream.recv().await.is_some() {
        chunk_count += 1;
        if chunk_count.is_multiple_of(64) {
            if let Some(sample) = current_rss_kib() {
                rss_peak = rss_peak.max(sample);
            }
        }
    }

    let metrics = stream
        .await_metrics()
        .await
        .expect("replay metrics should be delivered");
    assert_eq!(metrics.emitted_chunks, MAX_REPLAY_MAX_ITEMS);
    assert!(!metrics.cancelled);
    assert!(!metrics.timed_out);
    assert_eq!(chunk_count, MAX_REPLAY_MAX_ITEMS);

    let replay_payload_budget_kib =
        ((MAX_REPLAY_MAX_ITEMS * LARGE_STREAM_PAYLOAD_BYTES) / 1024) as u64;
    let rss_budget_kib = replay_payload_budget_kib
        .saturating_mul(3)
        .saturating_add(RSS_HEADROOM_KIB);
    let replay_rss_delta_kib = rss_peak.saturating_sub(rss_before_replay);

    assert!(
        replay_rss_delta_kib <= rss_budget_kib,
        "replay RSS delta exceeded budget: delta={}KiB budget={}KiB",
        replay_rss_delta_kib,
        rss_budget_kib
    );

    handle
        .shutdown()
        .await
        .expect("shutdown should succeed after replay memory test");
}

use grip::introspection::decode::{decode_frame, DecodeLimits, EncodedFrame};
use grip::persistence::{
    CommitPolicy, CommitRequest, PersistenceWriteHandle, ReplayRequest,
    DEFAULT_WRITE_QUEUE_CAPACITY,
};
use grip::transport::adapter::{
    CloseReason, TransportAdapterKind, TransportEvent, TransportTarget,
};
use grip::transport::build_transport_adapter;
use grip::transport::metadata::{encode_data_plane_header, DataPlaneHeader};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

const STREAM_OPEN_P99_BUDGET_MS: f64 = 150.0;
const FRAME_DECODE_P99_BUDGET_MS: f64 = 8.0;
const PERSISTENCE_COMMIT_P99_BUDGET_MS: f64 = 30.0;
const REPLAY_FIRST_BYTE_P99_BUDGET_MS: f64 = 200.0;
const MEMORY_BUDGET_RATIO: f64 = 0.70;

#[tokio::test(flavor = "current_thread")]
async fn phase03_budget_gate_load_generates_p99_latency_and_memory_report() {
    let scale = env_usize("PHASE03_BUDGET_SCALE", 1).clamp(1, 32);
    let hard_limit_mib = env_usize("PHASE03_BUDGET_HARD_LIMIT_MIB", 256).max(1);
    let report_path = env_path(
        "PHASE03_BUDGET_REPORT_PATH",
        "ci-artifacts/phase03-budget/phase03-budget-gate-report.md",
    );

    let stream_open_iterations = 32 * scale;
    let frame_decode_iterations = 512 * scale;
    let persistence_commit_iterations = 256 * scale;
    let replay_iterations = 64 * scale;

    let mut peak_rss_kib = current_rss_kib().expect("RSS should be readable before load run");
    let rss_start_kib = peak_rss_kib;

    let stream_open_samples =
        measure_stream_open_latency(stream_open_iterations, &mut peak_rss_kib).await;
    let frame_decode_samples =
        measure_frame_decode_latency(frame_decode_iterations, &mut peak_rss_kib);
    let (persistence_commit_samples, replay_first_byte_samples) = measure_persistence_latencies(
        persistence_commit_iterations,
        replay_iterations,
        &mut peak_rss_kib,
    )
    .await;

    let stream_open_p99_ms = duration_to_ms(p99_duration(&stream_open_samples));
    let frame_decode_p99_ms = duration_to_ms(p99_duration(&frame_decode_samples));
    let persistence_commit_p99_ms = duration_to_ms(p99_duration(&persistence_commit_samples));
    let replay_first_byte_p99_ms = duration_to_ms(p99_duration(&replay_first_byte_samples));

    let hard_limit_kib = (hard_limit_mib as f64) * 1024.0;
    let peak_memory_ratio = peak_rss_kib as f64 / hard_limit_kib;
    let rss_drift_percent = if rss_start_kib == 0 {
        0.0
    } else {
        ((peak_rss_kib.saturating_sub(rss_start_kib)) as f64 / rss_start_kib as f64) * 100.0
    };

    assert!(
        stream_open_p99_ms <= STREAM_OPEN_P99_BUDGET_MS,
        "stream-open p99 exceeded budget: observed={stream_open_p99_ms:.3}ms budget={STREAM_OPEN_P99_BUDGET_MS:.1}ms"
    );
    assert!(
        frame_decode_p99_ms <= FRAME_DECODE_P99_BUDGET_MS,
        "frame-decode p99 exceeded budget: observed={frame_decode_p99_ms:.3}ms budget={FRAME_DECODE_P99_BUDGET_MS:.1}ms"
    );
    assert!(
        persistence_commit_p99_ms <= PERSISTENCE_COMMIT_P99_BUDGET_MS,
        "persistence-commit p99 exceeded budget: observed={persistence_commit_p99_ms:.3}ms budget={PERSISTENCE_COMMIT_P99_BUDGET_MS:.1}ms"
    );
    assert!(
        replay_first_byte_p99_ms <= REPLAY_FIRST_BYTE_P99_BUDGET_MS,
        "replay-first-byte p99 exceeded budget: observed={replay_first_byte_p99_ms:.3}ms budget={REPLAY_FIRST_BYTE_P99_BUDGET_MS:.1}ms"
    );
    assert!(
        peak_memory_ratio <= MEMORY_BUDGET_RATIO,
        "memory peak ratio exceeded budget: observed={peak_memory_ratio:.4} budget={MEMORY_BUDGET_RATIO:.2}"
    );

    write_report(
        &report_path,
        &BudgetGateReport {
            scale,
            hard_limit_mib,
            stream_open_iterations,
            frame_decode_iterations,
            persistence_commit_iterations,
            replay_iterations,
            stream_open_p99_ms,
            frame_decode_p99_ms,
            persistence_commit_p99_ms,
            replay_first_byte_p99_ms,
            peak_rss_kib,
            peak_memory_ratio,
            rss_drift_percent,
        },
    )
    .expect("report should be written");
}

#[derive(Debug, Clone, Copy)]
struct BudgetGateReport {
    scale: usize,
    hard_limit_mib: usize,
    stream_open_iterations: usize,
    frame_decode_iterations: usize,
    persistence_commit_iterations: usize,
    replay_iterations: usize,
    stream_open_p99_ms: f64,
    frame_decode_p99_ms: f64,
    persistence_commit_p99_ms: f64,
    replay_first_byte_p99_ms: f64,
    peak_rss_kib: u64,
    peak_memory_ratio: f64,
    rss_drift_percent: f64,
}

async fn measure_stream_open_latency(iterations: usize, peak_rss_kib: &mut u64) -> Vec<Duration> {
    let mut samples = Vec::with_capacity(iterations * 2);

    for kind in [TransportAdapterKind::Quic, TransportAdapterKind::WebSocket] {
        for _ in 0..iterations {
            let mut adapter = build_transport_adapter(kind);
            let target = TransportTarget::try_new("127.0.0.1:443").expect("target should be valid");

            let start = Instant::now();
            adapter
                .connect(target)
                .await
                .expect("connect should succeed during load scenario");
            let event = adapter
                .recv()
                .await
                .expect("connected event should be emitted during load scenario");
            assert!(matches!(event, TransportEvent::Connected { .. }));
            samples.push(start.elapsed());

            adapter
                .close(CloseReason::Graceful)
                .await
                .expect("close should succeed during load scenario");
            let closed = adapter
                .recv()
                .await
                .expect("close event should be emitted during load scenario");
            assert_eq!(closed, TransportEvent::Closed(CloseReason::Graceful));
        }
        sample_rss_peak(peak_rss_kib);
    }

    samples
}

fn measure_frame_decode_latency(iterations: usize, peak_rss_kib: &mut u64) -> Vec<Duration> {
    let payload = vec![0xAB; 1024];
    let header = DataPlaneHeader::new(77, payload.len()).expect("header fixture should be valid");
    let metadata = encode_data_plane_header(&header).expect("header fixture should encode");
    let frame = EncodedFrame::new(&metadata, &payload);

    let mut samples = Vec::with_capacity(iterations);
    for idx in 0..iterations {
        let start = Instant::now();
        let decoded = decode_frame(frame, DecodeLimits::new(2048))
            .expect("decode should succeed in budget gate load scenario");
        samples.push(start.elapsed());
        assert_eq!(decoded.stream_id, 77);

        if idx % 128 == 0 {
            sample_rss_peak(peak_rss_kib);
        }
    }

    samples
}

async fn measure_persistence_latencies(
    commit_iterations: usize,
    replay_iterations: usize,
    peak_rss_kib: &mut u64,
) -> (Vec<Duration>, Vec<Duration>) {
    let handle =
        PersistenceWriteHandle::start(DEFAULT_WRITE_QUEUE_CAPACITY, CommitPolicy::default())
            .expect("persistence actor should start");

    let mut commit_samples = Vec::with_capacity(commit_iterations);
    for idx in 0..commit_iterations {
        let start = Instant::now();
        let receipt = handle
            .commit(CommitRequest::new(
                ((idx % 32) + 1) as u64,
                format!("payload-{idx}").into_bytes(),
            ))
            .await
            .expect("commit should succeed during load scenario");
        commit_samples.push(start.elapsed());
        assert!(receipt.commit_index >= 1);

        if idx % 64 == 0 {
            sample_rss_peak(peak_rss_kib);
        }
    }

    let mut replay_samples = Vec::with_capacity(replay_iterations);
    for _ in 0..replay_iterations {
        let mut stream = handle
            .start_replay_stream(ReplayRequest {
                start_commit_index: 1,
                max_items: 1,
                window_capacity: 1,
                chunk_send_timeout: Duration::from_millis(25),
            })
            .await
            .expect("replay stream should start during load scenario");

        let start = Instant::now();
        let first_chunk = stream
            .recv()
            .await
            .expect("replay should deliver first chunk");
        replay_samples.push(start.elapsed());
        assert_eq!(first_chunk.commit_index, 1);

        let metrics = stream
            .await_metrics()
            .await
            .expect("replay metrics should be available");
        assert!(metrics.start_to_first_byte.is_some());
        assert!(!metrics.timed_out);
    }

    handle
        .shutdown()
        .await
        .expect("persistence actor should shutdown cleanly");
    sample_rss_peak(peak_rss_kib);

    (commit_samples, replay_samples)
}

fn sample_rss_peak(peak_rss_kib: &mut u64) {
    if let Some(current) = current_rss_kib() {
        *peak_rss_kib = (*peak_rss_kib).max(current);
    }
}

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

fn p99_duration(samples: &[Duration]) -> Duration {
    assert!(!samples.is_empty(), "p99 requires at least one sample");
    let mut ordered = samples.to_vec();
    ordered.sort_unstable();
    let len = ordered.len();
    let rank = (len * 99).div_ceil(100);
    ordered[rank.saturating_sub(1).min(len.saturating_sub(1))]
}

fn duration_to_ms(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

fn env_usize(name: &str, default: usize) -> usize {
    std::env::var(name)
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(default)
}

fn env_path(name: &str, default: &str) -> PathBuf {
    std::env::var(name)
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(default))
}

fn write_report(path: &Path, report: &BudgetGateReport) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    let contents = format!(
        "# Phase 03 Budget Gate Load Report\n\n\
Scale: {}\n\
Hard limit: {} MiB\n\n\
## Scenario\n\n\
- stream-open iterations per adapter: {}\n\
- frame-decode iterations: {}\n\
- persistence-commit iterations: {}\n\
- replay-first-byte iterations: {}\n\n\
## Gate Results\n\n\
| Gate | Observed | Budget | Status |\n\
| --- | ---: | ---: | --- |\n\
| stream_open_p99_ms | {:.3} ms | <= {:.1} ms | PASS |\n\
| frame_decode_p99_ms | {:.3} ms | <= {:.1} ms | PASS |\n\
| persistence_commit_p99_ms | {:.3} ms | <= {:.1} ms | PASS |\n\
| replay_first_byte_p99_ms | {:.3} ms | <= {:.1} ms | PASS |\n\
| memory_peak_ratio | {:.4} | <= {:.2} | PASS |\n\n\
## Memory Details\n\n\
- peak_rss_kib: {}\n\
- rss_drift_percent_from_start: {:.2}%\n",
        report.scale,
        report.hard_limit_mib,
        report.stream_open_iterations,
        report.frame_decode_iterations,
        report.persistence_commit_iterations,
        report.replay_iterations,
        report.stream_open_p99_ms,
        STREAM_OPEN_P99_BUDGET_MS,
        report.frame_decode_p99_ms,
        FRAME_DECODE_P99_BUDGET_MS,
        report.persistence_commit_p99_ms,
        PERSISTENCE_COMMIT_P99_BUDGET_MS,
        report.replay_first_byte_p99_ms,
        REPLAY_FIRST_BYTE_P99_BUDGET_MS,
        report.peak_memory_ratio,
        MEMORY_BUDGET_RATIO,
        report.peak_rss_kib,
        report.rss_drift_percent
    );

    fs::write(path, contents)
}

use grip::persistence::{
    CommitPolicy, CommitRequest, FsyncMode, PendingCommit, PersistenceWriteHandle,
    DEFAULT_WRITE_QUEUE_CAPACITY,
};
use std::collections::VecDeque;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const COMMIT_P95_TARGET_MS: f64 = 20.0;
const COMMIT_P99_TARGET_MS: f64 = 30.0;

#[derive(Debug, Clone, Copy)]
struct CommitPolicyProfile {
    name: &'static str,
    policy: CommitPolicy,
    in_flight_limit: usize,
}

#[derive(Debug, Clone)]
struct CommitPolicyBenchmarkResult {
    name: &'static str,
    max_batch_items: usize,
    max_batch_delay_ms: u64,
    iterations: usize,
    payload_bytes: usize,
    throughput_ops_per_sec: f64,
    commit_p95_ms: f64,
    commit_p99_ms: f64,
}

#[tokio::test(flavor = "current_thread")]
async fn commit_policy_benchmark_reports_p95_p99_against_targets() {
    let iterations = env_usize("PHASE02_COMMIT_POLICY_ITERATIONS", 2048).clamp(256, 50_000);
    let payload_bytes = env_usize("PHASE02_COMMIT_POLICY_PAYLOAD_BYTES", 256).clamp(16, 16_384);
    let report_path = env_path(
        "PHASE02_COMMIT_POLICY_BENCHMARK_REPORT_PATH",
        "ci-artifacts/phase02-commit-policy/commit-policy-benchmark-report.md",
    );

    let mut results = Vec::with_capacity(3);
    for profile in commit_policy_profiles() {
        let result = run_commit_policy_profile(profile, iterations, payload_bytes).await;
        results.push(result);
    }

    let default_result = results
        .iter()
        .find(|result| result.name == "balanced-durable")
        .expect("default commit policy benchmark result should exist");

    assert!(
        default_result.commit_p95_ms <= COMMIT_P95_TARGET_MS,
        "balanced-durable commit p95 exceeded target: observed={:.3}ms target={:.1}ms",
        default_result.commit_p95_ms,
        COMMIT_P95_TARGET_MS
    );
    assert!(
        default_result.commit_p99_ms <= COMMIT_P99_TARGET_MS,
        "balanced-durable commit p99 exceeded target: observed={:.3}ms target={:.1}ms",
        default_result.commit_p99_ms,
        COMMIT_P99_TARGET_MS
    );

    write_report(
        &report_path,
        iterations,
        payload_bytes,
        &results,
        COMMIT_P95_TARGET_MS,
        COMMIT_P99_TARGET_MS,
    )
    .expect("commit-policy benchmark report should be written");

    let report = fs::read_to_string(&report_path).expect("benchmark report should be readable");
    assert!(report.contains("# Phase 02 CommitPolicy Benchmark Report"));
    assert!(report.contains("balanced-durable"));
    assert!(report.contains("throughput-durable"));
    assert!(report.contains("commit_p95_ms"));
    assert!(report.contains("commit_p99_ms"));
}

fn commit_policy_profiles() -> [CommitPolicyProfile; 3] {
    [
        CommitPolicyProfile {
            name: "low-latency-durable",
            policy: CommitPolicy {
                max_batch_items: 32,
                max_batch_delay: Duration::from_millis(2),
                fsync_mode: FsyncMode::EveryBatch,
            },
            in_flight_limit: 64,
        },
        CommitPolicyProfile {
            name: "balanced-durable",
            policy: CommitPolicy::default(),
            in_flight_limit: 256,
        },
        CommitPolicyProfile {
            name: "throughput-durable",
            policy: CommitPolicy {
                max_batch_items: 256,
                max_batch_delay: Duration::from_millis(16),
                fsync_mode: FsyncMode::EveryBatch,
            },
            in_flight_limit: 512,
        },
    ]
}

async fn run_commit_policy_profile(
    profile: CommitPolicyProfile,
    iterations: usize,
    payload_bytes: usize,
) -> CommitPolicyBenchmarkResult {
    let queue_capacity =
        (iterations + profile.in_flight_limit + 64).max(DEFAULT_WRITE_QUEUE_CAPACITY);
    let handle = PersistenceWriteHandle::start(queue_capacity, profile.policy)
        .expect("commit policy benchmark actor should start");

    let mut pending = VecDeque::with_capacity(profile.in_flight_limit * 2);
    let mut samples = Vec::with_capacity(iterations);
    let payload_template = vec![0xA5; payload_bytes];

    let benchmark_start = Instant::now();
    for index in 0..iterations {
        let mut payload = payload_template.clone();
        payload[0] = (index & 0xFF) as u8;
        let stream_id = ((index % 32) + 1) as u64;
        let request = CommitRequest::new(stream_id, payload);

        let sample_start = Instant::now();
        let pending_commit = handle
            .try_enqueue_commit(request)
            .expect("queue capacity sizing should prevent benchmark overflow");
        pending.push_back((sample_start, pending_commit));

        if pending.len() >= profile.in_flight_limit {
            await_one_commit(&mut pending, &mut samples).await;
        }
    }

    while !pending.is_empty() {
        await_one_commit(&mut pending, &mut samples).await;
    }

    let elapsed = benchmark_start.elapsed();
    handle
        .shutdown()
        .await
        .expect("commit policy benchmark actor should shutdown cleanly");

    CommitPolicyBenchmarkResult {
        name: profile.name,
        max_batch_items: profile.policy.max_batch_items,
        max_batch_delay_ms: duration_to_ms_u64(profile.policy.max_batch_delay),
        iterations,
        payload_bytes,
        throughput_ops_per_sec: iterations as f64 / elapsed.as_secs_f64().max(f64::EPSILON),
        commit_p95_ms: duration_to_ms(percentile_duration(&samples, 95)),
        commit_p99_ms: duration_to_ms(percentile_duration(&samples, 99)),
    }
}

async fn await_one_commit(
    pending: &mut VecDeque<(Instant, PendingCommit)>,
    samples: &mut Vec<Duration>,
) {
    let (sample_start, pending_commit) = pending
        .pop_front()
        .expect("pending queue should contain benchmark sample");
    let receipt = pending_commit
        .await
        .expect("benchmark commit response should resolve")
        .expect("benchmark commit should succeed");
    assert!(receipt.commit_index >= 1);
    samples.push(sample_start.elapsed());
}

fn percentile_duration(samples: &[Duration], percentile: u8) -> Duration {
    assert!(
        !samples.is_empty(),
        "percentile requires at least one sample"
    );

    let mut ordered = samples.to_vec();
    ordered.sort_unstable();

    let percentile = percentile.clamp(1, 100) as usize;
    let len = ordered.len();
    let rank = (len * percentile).div_ceil(100);
    ordered[rank.saturating_sub(1).min(len.saturating_sub(1))]
}

fn duration_to_ms(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

fn duration_to_ms_u64(duration: Duration) -> u64 {
    duration.as_millis().min(u128::from(u64::MAX)) as u64
}

fn env_usize(name: &str, default: usize) -> usize {
    env::var(name)
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(default)
}

fn env_path(name: &str, default: &str) -> PathBuf {
    env::var(name)
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(default))
}

fn write_report(
    path: &Path,
    iterations: usize,
    payload_bytes: usize,
    results: &[CommitPolicyBenchmarkResult],
    p95_target_ms: f64,
    p99_target_ms: f64,
) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    let mut table_rows = String::with_capacity(2048);
    for result in results {
        let p95_status = if result.commit_p95_ms <= p95_target_ms {
            "PASS"
        } else {
            "FAIL"
        };
        let p99_status = if result.commit_p99_ms <= p99_target_ms {
            "PASS"
        } else {
            "FAIL"
        };

        table_rows.push_str(&format!(
            "| {} | {} | {} | {} | {} | {:.1} | {:.3} ({}) | {:.3} ({}) |\n",
            result.name,
            result.max_batch_items,
            result.max_batch_delay_ms,
            result.iterations,
            result.payload_bytes,
            result.throughput_ops_per_sec,
            result.commit_p95_ms,
            p95_status,
            result.commit_p99_ms,
            p99_status,
        ));
    }

    let contents = format!(
        "# Phase 02 CommitPolicy Benchmark Report\n\n\
Targets:\n\
- commit p95 <= {:.1}ms\n\
- commit p99 <= {:.1}ms\n\n\
Scenario:\n\
- iterations per profile: {}\n\
- payload bytes: {}\n\
- fsync mode: EveryBatch\n\n\
| profile | max_batch_items | max_batch_delay_ms | iterations | payload_bytes | throughput_ops_per_sec | commit_p95_ms | commit_p99_ms |\n\
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |\n\
{}",
        p95_target_ms,
        p99_target_ms,
        iterations,
        payload_bytes,
        table_rows,
    );

    fs::write(path, contents)
}

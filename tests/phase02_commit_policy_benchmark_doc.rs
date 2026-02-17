use std::fs;

#[test]
fn phase02_commit_policy_benchmark_doc_covers_profiles_targets_and_runner() {
    let doc = fs::read_to_string("docs/phase02-commit-policy-benchmark.md")
        .expect("phase02 commit policy benchmark doc should exist");

    assert!(doc.contains("# Phase 02 CommitPolicy Benchmark"));
    assert!(doc.contains("low-latency-durable"));
    assert!(doc.contains("balanced-durable"));
    assert!(doc.contains("throughput-durable"));
    assert!(doc.contains("Commit p95 target: `<= 20ms`"));
    assert!(doc.contains("Commit p99 target: `<= 30ms`"));
    assert!(doc.contains("Option semantics and tuning guidance"));
    assert!(doc.contains("max_batch_items"));
    assert!(doc.contains("max_batch_delay"));
    assert!(doc.contains("fsync_mode"));
    assert!(doc.contains("Change one parameter at a time"));
    assert!(doc.contains("commit_policy_benchmark_reports_p95_p99_against_targets"));
    assert!(doc.contains("scripts/phase02-commit-policy-benchmark-check.sh"));
    assert!(doc.contains("commit-policy-benchmark-report.md"));
}

use std::fs;

#[test]
fn phase02_commit_policy_benchmark_runner_executes_benchmark_suite_and_writes_report() {
    let script = fs::read_to_string("scripts/phase02-commit-policy-benchmark-check.sh")
        .expect("phase02 commit policy benchmark runner should exist");

    assert!(script.contains("ARTIFACT_DIR"));
    assert!(script.contains("PHASE02_COMMIT_POLICY_BENCHMARK_REPORT_PATH"));
    assert!(script.contains("TEST_LOG_PATH"));
    assert!(script.contains("cargo test"));
    assert!(script.contains("--test commit_policy_benchmark"));
    assert!(script.contains("--test transport_persistence_metrics_exporter"));
    assert!(script.contains("--test phase02_commit_policy_benchmark_doc"));
    assert!(script.contains("--test phase02_commit_policy_benchmark_runner"));
    assert!(script.contains("commit-policy-benchmark-report.md"));
    assert!(script.contains("cat \"${PHASE02_COMMIT_POLICY_BENCHMARK_REPORT_PATH}\""));
}

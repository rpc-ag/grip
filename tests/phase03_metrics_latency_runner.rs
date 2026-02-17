use std::fs;

#[test]
fn phase03_metrics_latency_runner_executes_tests_and_writes_report() {
    let script = fs::read_to_string("scripts/phase03-metrics-latency-check.sh")
        .expect("phase03 metrics/latency runner script should exist");

    assert!(script.contains("ARTIFACT_DIR"));
    assert!(script.contains("REPORT_PATH"));
    assert!(script.contains("TEST_LOG_PATH"));
    assert!(script.contains("PHASE03_LATENCY_ATTRIBUTION_REPORT_PATH"));
    assert!(script.contains("cargo test"));
    assert!(script.contains("--test phase03_metric_label_policy"));
    assert!(script.contains("--test phase03_latency_attribution"));
    assert!(script.contains("--test metrics_schema_snapshot"));
    assert!(script.contains("--test transport_persistence_metrics_exporter"));
    assert!(script.contains("--test phase03_telemetry_schema_doc"));
    assert!(script.contains("--test phase03_metrics_latency_docs"));
    assert!(script.contains("--test phase03_metrics_latency_runner"));
    assert!(script.contains("phase03-latency-attribution-report.md"));
}

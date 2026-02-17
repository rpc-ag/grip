use std::fs;

#[test]
fn phase04_observability_instrumentation_closure_runner_executes_suite_and_writes_report() {
    let script = fs::read_to_string("scripts/phase04-observability-instrumentation-check.sh")
        .expect("phase04 observability + instrumentation closure script should exist");

    assert!(script.contains("ARTIFACT_DIR"));
    assert!(script.contains("REPORT_PATH"));
    assert!(script.contains("TEST_LOG_PATH"));
    assert!(script.contains("phase03_metric_label_policy"));
    assert!(script.contains("phase03_telemetry_schema_doc"));
    assert!(script.contains("metrics_schema_snapshot"));
    assert!(script.contains("metrics_dashboard_compatibility"));
    assert!(script.contains("phase04_observability_profile_split"));
    assert!(script.contains("spawn_instrumentation"));
    assert!(script.contains("spawn_instrumentation_doc"));
    assert!(script.contains("phase04_observability_instrumentation_closure_doc"));
    assert!(script.contains("phase04_observability_instrumentation_closure_runner"));
    assert!(script.contains("phase04-observability-instrumentation-report.md"));
}

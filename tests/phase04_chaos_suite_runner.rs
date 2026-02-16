use std::fs;

#[test]
fn phase04_chaos_suite_runner_executes_tests_and_publishes_report() {
    let script = fs::read_to_string("scripts/phase04-chaos-suite-check.sh")
        .expect("phase04 chaos suite runner script should exist");

    assert!(script.contains("ARTIFACT_DIR"));
    assert!(script.contains("REPORT_PATH"));
    assert!(script.contains("TEST_LOG_PATH"));
    assert!(script.contains("PHASE04_CHAOS_SCALE"));
    assert!(script.contains("PHASE04_DEPENDENCY_RECOVERY_MAX_SECS"));
    assert!(script.contains("PHASE04_DEPENDENCY_RECOVERY_MIN_BPS"));
    assert!(script.contains("PHASE04_REGION_PROPAGATION_P99_MAX_SECS"));
    assert!(script.contains("PHASE04_REGION_STALE_HEALTH_MAX_SECS"));
    assert!(script.contains("PHASE04_CONTROL_PLANE_SATURATION_MAX_SECS"));
    assert!(script.contains("PHASE04_CHAOS_REPORT_PATH"));
    assert!(script.contains("cargo test"));
    assert!(script.contains("--test phase04_chaos_suite"));
    assert!(script.contains("--test phase04_chaos_suite_runner"));
    assert!(script.contains("--test phase04_chaos_suite_doc"));
    assert!(script.contains("phase04-chaos-suite-report.md"));
    assert!(script.contains("cat \"${REPORT_PATH}\""));
}

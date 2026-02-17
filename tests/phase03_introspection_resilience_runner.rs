use std::fs;

#[test]
fn phase03_introspection_resilience_runner_executes_tests_and_writes_report() {
    let script = fs::read_to_string("scripts/phase03-introspection-resilience-check.sh")
        .expect("phase03 introspection resilience runner script should exist");

    assert!(script.contains("ARTIFACT_DIR"));
    assert!(script.contains("REPORT_PATH"));
    assert!(script.contains("TEST_LOG_PATH"));
    assert!(script.contains("PHASE03_RESILIENCE_RING_CAPACITY"));
    assert!(script.contains("PHASE03_RESILIENCE_CHAOS_SEED"));
    assert!(script.contains("PHASE03_RESILIENCE_DELAY_PCT"));
    assert!(script.contains("PHASE03_RESILIENCE_DROP_PCT"));
    assert!(script.contains("PHASE03_RESILIENCE_RESET_PCT"));
    assert!(script.contains("PHASE03_RESILIENCE_SLOW_STORAGE_PCT"));
    assert!(script.contains("PHASE03_RESILIENCE_MAX_DELAY_MS"));
    assert!(script.contains("PHASE03_RESILIENCE_MAX_SLOW_STORAGE_MS"));
    assert!(script.contains("PHASE03_RESILIENCE_CHAOS_STEPS"));
    assert!(script.contains("PHASE03_RESILIENCE_REPORT_PATH"));
    assert!(script.contains("cargo test"));
    assert!(script.contains("--test phase03_introspection_resilience"));
    assert!(script.contains("--test phase03_introspection_resilience_runner"));
    assert!(script.contains("--test phase03_introspection_resilience_doc"));
    assert!(script.contains("phase03-introspection-resilience-report.md"));
    assert!(script.contains("cat \"${REPORT_PATH}\""));
}

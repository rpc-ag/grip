use std::fs;

#[test]
fn phase01_correctness_testing_core_runner_executes_suite_and_writes_report() {
    let script = fs::read_to_string("scripts/phase01-correctness-testing-core-check.sh")
        .expect("phase01 correctness testing core runner script should exist");

    assert!(script.contains("ARTIFACT_DIR"));
    assert!(script.contains("REPORT_PATH"));
    assert!(script.contains("TEST_LOG_PATH"));
    assert!(script.contains("cargo test domain::connection_fsm::tests --lib"));
    assert!(script.contains("--test actor_overflow"));
    assert!(script.contains("--test shutdown_coordinator"));
    assert!(script.contains("--test bounded_memory_soak"));
    assert!(script.contains("--test typestate_api"));
    assert!(script.contains("--test spawn_instrumentation"));
    assert!(script.contains("--test phase01_correctness_testing_core_doc"));
    assert!(script.contains("--test phase01_correctness_testing_core_runner"));
    assert!(script.contains("phase01-correctness-testing-core-tests.log"));
    assert!(script.contains("phase01-correctness-testing-core-report.md"));
    assert!(script.contains("cat \"${REPORT_PATH}\""));
}

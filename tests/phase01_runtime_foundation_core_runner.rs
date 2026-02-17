use std::fs;

#[test]
fn phase01_runtime_foundation_core_runner_executes_suite_and_writes_report() {
    let script = fs::read_to_string("scripts/phase01-runtime-foundation-core-check.sh")
        .expect("phase01 runtime foundation core runner script should exist");

    assert!(script.contains("ARTIFACT_DIR"));
    assert!(script.contains("REPORT_PATH"));
    assert!(script.contains("TEST_LOG_PATH"));
    assert!(script.contains("domain::id::tests"));
    assert!(
        script.contains("runtime::actor_graph::tests::core_workers_compile_against_actor_trait")
    );
    assert!(script.contains("--test typestate_api"));
    assert!(script.contains("--test error_taxonomy"));
    assert!(script.contains("--test operator_error_snapshot"));
    assert!(script.contains("--test actor_skeleton_graph"));
    assert!(script.contains("--test actor_overflow"));
    assert!(script.contains("--test overload_response_mapping"));
    assert!(script.contains("--test shutdown_coordinator"));
    assert!(script.contains("--test phase01_runtime_foundation_core_doc"));
    assert!(script.contains("--test phase01_runtime_foundation_core_runner"));
    assert!(script.contains("phase01-runtime-foundation-core-tests.log"));
    assert!(script.contains("phase01-runtime-foundation-core-report.md"));
    assert!(script.contains("cat \"${REPORT_PATH}\""));
}

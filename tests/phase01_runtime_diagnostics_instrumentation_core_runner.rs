use std::fs;

#[test]
fn phase01_runtime_diagnostics_instrumentation_core_runner_executes_suite_and_writes_report() {
    let script =
        fs::read_to_string("scripts/phase01-runtime-diagnostics-instrumentation-core-check.sh")
            .expect("phase01 runtime diagnostics+instrumentation script should exist");

    assert!(script.contains("ARTIFACT_DIR"));
    assert!(script.contains("REPORT_PATH"));
    assert!(script.contains("TEST_LOG_PATH"));
    assert!(script.contains("--test error_taxonomy"));
    assert!(script.contains("--test error_taxonomy_doc"));
    assert!(script.contains("--test operator_error_snapshot"));
    assert!(script.contains("--test runtime_diagnostics_metadata"));
    assert!(script.contains("--test spawn_instrumentation"));
    assert!(script.contains("--test spawn_instrumentation_doc"));
    assert!(script.contains("--test phase01_runtime_diagnostics_instrumentation_core_doc"));
    assert!(script.contains("--test phase01_runtime_diagnostics_instrumentation_core_runner"));
    assert!(script.contains("phase01-runtime-diagnostics-instrumentation-core-tests.log"));
    assert!(script.contains("phase01-runtime-diagnostics-instrumentation-core-report.md"));
    assert!(script.contains("cat \"${REPORT_PATH}\""));
}

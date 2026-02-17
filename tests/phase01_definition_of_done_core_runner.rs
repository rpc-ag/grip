use std::fs;

#[test]
fn phase01_definition_of_done_core_runner_executes_suite_and_writes_report() {
    let script = fs::read_to_string("scripts/phase01-definition-of-done-core-check.sh")
        .expect("phase01 definition-of-done core script should exist");

    assert!(script.contains("ARTIFACT_DIR"));
    assert!(script.contains("REPORT_PATH"));
    assert!(script.contains("TEST_LOG_PATH"));
    assert!(script.contains("STATIC_LOG_PATH"));
    assert!(script.contains("cargo fmt --all --check"));
    assert!(script.contains("phase_owned_files=("));
    assert!(script.contains("sed '/#\\[cfg(test)\\]/,$d'"));
    assert!(script.contains("unwrap|expect"));
    assert!(script.contains("direct_spawn_offenders="));
    assert!(script.contains("rg -n \"tokio::spawn\\\\(\""));
    assert!(script.contains("core_workers_compile_against_actor_trait"));
    assert!(script.contains("--test actor_skeleton_graph"));
    assert!(script.contains("--test actor_overflow"));
    assert!(script.contains("--test mailbox_mode_transitions"));
    assert!(script.contains("--test shutdown_coordinator"));
    assert!(script.contains("--test spawn_instrumentation"));
    assert!(script.contains("--test config_budget_validation"));
    assert!(script.contains("--test saturation_guardrail"));
    assert!(script.contains("--test rust_house_gates_ci"));
    assert!(script.contains("--test phase01_definition_of_done_core_doc"));
    assert!(script.contains("--test phase01_definition_of_done_core_runner"));
    assert!(script.contains("phase01-definition-of-done-core-static-checks.log"));
    assert!(script.contains("phase01-definition-of-done-core-tests.log"));
    assert!(script.contains("phase01-definition-of-done-core-report.md"));
    assert!(script.contains("cat \"${REPORT_PATH}\""));
}

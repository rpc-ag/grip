use std::fs;

#[test]
fn phase02_documentation_closure_runner_executes_doc_suite_and_writes_report() {
    let script = fs::read_to_string("scripts/phase02-documentation-closure-check.sh")
        .expect("phase02 documentation closure runner script should exist");

    assert!(script.contains("ARTIFACT_DIR"));
    assert!(script.contains("REPORT_PATH"));
    assert!(script.contains("TEST_LOG_PATH"));
    assert!(script.contains("cargo test"));
    assert!(script.contains("--test transport_adapter_parity_conformance"));
    assert!(script.contains("--test phase02_transport_golden_trace_doc"));
    assert!(script.contains("--test persistence_queue_backpressure_table_doc"));
    assert!(script.contains("--test phase02_commit_policy_benchmark_doc"));
    assert!(script.contains("--test phase02_replay_cap_operations_doc"));
    assert!(script.contains("--test operator_degraded_mode_runbook_doc"));
    assert!(script.contains("--test phase02_documentation_closure_runner"));
    assert!(script.contains("phase02-docs-closure-report.md"));
    assert!(script.contains("cat \"${REPORT_PATH}\""));
}

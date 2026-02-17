use std::fs;

#[test]
fn phase04_extension_process_boundary_runner_executes_tests_and_writes_artifacts() {
    let script = fs::read_to_string("scripts/phase04-extension-process-boundary-check.sh")
        .expect("phase04 extension process runner script should exist");

    assert!(script.contains("ARTIFACT_DIR"));
    assert!(script.contains("CONTRACT_PATH"));
    assert!(script.contains("SUMMARY_PATH"));
    assert!(script.contains("TEST_LOG_PATH"));
    assert!(script.contains("PHASE04_EXTENSION_PROCESS_CONTRACT_PATH"));
    assert!(script.contains("PHASE04_EXTENSION_PROCESS_SUMMARY_PATH"));
    assert!(script.contains("cargo test"));
    assert!(script.contains("--test phase04_extension_process_boundary"));
    assert!(script.contains("--test phase04_extension_process_boundary_runner"));
    assert!(script.contains("--test phase04_extension_process_boundary_doc"));
    assert!(script.contains("phase04-extension-process-contract.json"));
    assert!(script.contains("phase04-extension-process-summary.md"));
}

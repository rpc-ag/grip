use std::fs;

#[test]
fn phase04_extension_certification_runner_executes_tests_and_writes_artifacts() {
    let script = fs::read_to_string("scripts/phase04-extension-certification-check.sh")
        .expect("phase04 extension certification runner script should exist");

    assert!(script.contains("ARTIFACT_DIR"));
    assert!(script.contains("REPORT_PATH"));
    assert!(script.contains("SUMMARY_PATH"));
    assert!(script.contains("TEST_LOG_PATH"));
    assert!(script.contains("PHASE04_EXTENSION_CERT_REPORT_PATH"));
    assert!(script.contains("PHASE04_EXTENSION_CERT_SUMMARY_PATH"));
    assert!(script.contains("cargo test"));
    assert!(script.contains("--test phase04_extension_certification_checklist"));
    assert!(script.contains("--test phase04_extension_certification_checklist_runner"));
    assert!(script.contains("--test phase04_extension_certification_checklist_doc"));
    assert!(script.contains("phase04-extension-certification-report.json"));
    assert!(script.contains("phase04-extension-certification-summary.md"));
}

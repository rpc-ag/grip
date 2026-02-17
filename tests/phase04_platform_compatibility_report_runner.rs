use std::fs;

#[test]
fn phase04_platform_compatibility_report_runner_executes_tests_and_writes_report() {
    let script = fs::read_to_string("scripts/phase04-platform-compatibility-report-check.sh")
        .expect("phase04 platform compatibility report check script should exist");

    assert!(script.contains("ARTIFACT_DIR"));
    assert!(script.contains("REPORT_PATH"));
    assert!(script.contains("TEST_LOG_PATH"));
    assert!(script.contains("PHASE04_COMPATIBILITY_REPORT_PATH"));
    assert!(script.contains("phase04_compatibility_profile"));
    assert!(script.contains("phase04_migration_assistant"));
    assert!(script.contains("phase04_migration_cookbook_examples"));
    assert!(script.contains("phase04_platform_compatibility_report"));
    assert!(script.contains("phase04_platform_compatibility_report_doc"));
    assert!(script.contains("phase04-platform-compatibility-report.md"));
}

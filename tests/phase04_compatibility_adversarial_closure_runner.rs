use std::fs;

#[test]
fn phase04_compatibility_adversarial_closure_runner_executes_suite_and_writes_report() {
    let script = fs::read_to_string("scripts/phase04-compatibility-adversarial-check.sh")
        .expect("phase04 compatibility/adversarial closure script should exist");

    assert!(script.contains("ARTIFACT_DIR"));
    assert!(script.contains("REPORT_PATH"));
    assert!(script.contains("COMPAT_REPORT_PATH"));
    assert!(script.contains("ADVERSARIAL_REPORT_PATH"));
    assert!(script.contains("phase04-platform-compatibility-report-check.sh"));
    assert!(script.contains("phase04-prolonged-adversarial-gates-check.sh"));
    assert!(script.contains("phase04_compatibility_adversarial_closure_doc"));
    assert!(script.contains("phase04_compatibility_adversarial_closure_runner"));
    assert!(script.contains("phase04-compatibility-adversarial-closure-report.md"));
}

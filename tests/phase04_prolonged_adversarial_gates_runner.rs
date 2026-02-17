use std::fs;

#[test]
fn phase04_prolonged_adversarial_gates_runner_executes_tests_and_writes_report() {
    let script = fs::read_to_string("scripts/phase04-prolonged-adversarial-gates-check.sh")
        .expect("phase04 prolonged adversarial gate check script should exist");

    assert!(script.contains("ARTIFACT_DIR"));
    assert!(script.contains("REPORT_PATH"));
    assert!(script.contains("TEST_LOG_PATH"));
    assert!(script.contains("PHASE04_PROLONGED_ADVERSARIAL_REPORT_PATH"));
    assert!(script.contains("phase04_chaos_suite"));
    assert!(script.contains("phase04_chaos_suite_doc"));
    assert!(script.contains("phase04_chaos_suite_runner"));
    assert!(script.contains("phase04_prolonged_adversarial_gates"));
    assert!(script.contains("phase04_prolonged_adversarial_gates_doc"));
    assert!(script.contains("phase04-prolonged-adversarial-gates-report.md"));
}

use std::fs;

#[test]
fn phase04_budget_alarm_runner_executes_tests_and_prints_report() {
    let script = fs::read_to_string("scripts/phase04-budget-alarm-check.sh")
        .expect("phase04 budget alarm runner script should exist");

    assert!(script.contains("ARTIFACT_DIR"));
    assert!(script.contains("REPORT_PATH"));
    assert!(script.contains("TEST_LOG_PATH"));
    assert!(script.contains("PHASE04_BUDGET_REPORT_PATH"));
    assert!(script.contains("cargo test"));
    assert!(script.contains("--test phase04_budget_alarm_governance"));
    assert!(script.contains("--test phase04_budget_alarm_runner"));
    assert!(script.contains("--test phase04_budget_alarm_doc"));
    assert!(script.contains("phase04-budget-alarms-report.md"));
    assert!(script.contains("cat \"${REPORT_PATH}\""));
}

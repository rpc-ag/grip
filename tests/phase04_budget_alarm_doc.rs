use std::fs;

#[test]
fn phase04_budget_alarm_doc_covers_calibration_hard_block_and_exception_governance() {
    let doc = fs::read_to_string("docs/phase04-budget-alarms.md")
        .expect("phase04 budget alarms doc should exist");

    assert!(doc.contains("warn-only"));
    assert!(doc.contains("14 days"));
    assert!(doc.contains("hard-block"));
    assert!(doc.contains("dual approval"));
    assert!(doc.contains("7-day"));
    assert!(doc.contains("max 2"));
    assert!(doc.contains("src/domain/budget_alarm_governance.rs"));
    assert!(doc.contains("scripts/phase04-budget-alarm-check.sh"));
    assert!(doc.contains("phase04-budget-alarms-report.md"));
    assert!(doc.contains(
        "cargo test --test phase04_budget_alarm_governance --test phase04_budget_alarm_runner --test phase04_budget_alarm_doc -- --test-threads=1"
    ));
    assert!(doc.contains("bash scripts/phase04-budget-alarm-check.sh"));
}

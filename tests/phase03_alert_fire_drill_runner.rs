use std::fs;

#[test]
fn phase03_alert_fire_drill_runner_invokes_fire_drill_tests_and_prints_report() {
    let script = fs::read_to_string("scripts/phase03-synthetic-alert-drill.sh")
        .expect("phase03 synthetic alert drill runner should exist");

    assert!(script.contains("PHASE03_ALERT_FIRE_DRILL_REPORT_PATH"));
    assert!(script.contains("cargo test --test phase03_observability_dashboards_alerts --test phase03_alert_fire_drill --test phase03_alert_fire_drill_runner --test phase03_observability_dashboards_alerts_doc -- --test-threads=1"));
    assert!(script.contains("cat \"${PHASE03_ALERT_FIRE_DRILL_REPORT_PATH}\""));
}

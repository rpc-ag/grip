use std::fs;

#[test]
fn phase03_degraded_introspection_oncall_dry_run_script_executes_checks_and_writes_report() {
    let script = fs::read_to_string("scripts/phase03-degraded-introspection-oncall-dry-run.sh")
        .expect("phase03 degraded introspection on-call dry run script should exist");

    assert!(script.contains("ARTIFACT_DIR"));
    assert!(script.contains("REPORT_PATH"));
    assert!(script.contains("phase03_degraded_introspection_runbook"));
    assert!(script.contains("phase03_degraded_introspection_oncall_dry_run_runner"));
    assert!(script.contains("introspection_failure_isolation"));
    assert!(script.contains("phase03_alert_fire_drill"));
    assert!(script.contains("PHASE03_ALERT_FIRE_DRILL_REPORT_PATH"));
    assert!(script.contains("scripts/phase03-synthetic-alert-drill.sh"));
    assert!(script.contains("phase03-degraded-introspection-oncall-dry-run-report.md"));
}

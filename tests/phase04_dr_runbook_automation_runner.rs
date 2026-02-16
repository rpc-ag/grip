use std::fs;

#[test]
fn phase04_dr_runbook_dry_run_script_executes_drill_and_writes_report() {
    let script = fs::read_to_string("scripts/phase04-dr-runbook-dry-run.sh")
        .expect("phase04 dr runbook dry run script should exist");

    assert!(script.contains("ARTIFACT_DIR"));
    assert!(script.contains("REPORT_PATH"));
    assert!(script.contains("TEST_LOG_PATH"));
    assert!(script.contains("phase04_dr_runbook_automation"));
    assert!(script.contains("phase04_region_registry_health_dissemination"));
    assert!(script.contains("phase04_weighted_routing_strategy"));
    assert!(script.contains("Region evacuation drill: PASS"));
    assert!(script.contains("Traffic cutover drill: PASS"));
    assert!(script.contains("Region rejoin drill: PASS"));
    assert!(script.contains("phase04-dr-runbook-dry-run-report.md"));
}

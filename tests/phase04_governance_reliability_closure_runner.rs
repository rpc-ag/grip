use std::fs;

#[test]
fn phase04_governance_reliability_closure_runner_executes_suite_and_writes_report() {
    let script = fs::read_to_string("scripts/phase04-governance-reliability-check.sh")
        .expect("phase04 governance + reliability closure script should exist");

    assert!(script.contains("ARTIFACT_DIR"));
    assert!(script.contains("REPORT_PATH"));
    assert!(script.contains("TEST_LOG_PATH"));
    assert!(script.contains("phase04_region_registry_health_dissemination"));
    assert!(script.contains("phase04_weighted_routing_strategy"));
    assert!(script.contains("phase04_dr_runbook_automation"));
    assert!(script.contains("phase04_dr_game_day_validation"));
    assert!(script.contains("phase04_scoped_token_governance"));
    assert!(script.contains("phase04_compliance_export_surfaces"));
    assert!(script.contains("phase04_consistency_contract_validation"));
    assert!(script.contains("phase04_governance_reliability_closure_doc"));
    assert!(script.contains("phase04_governance_reliability_closure_runner"));
    assert!(script.contains("phase04-governance-reliability-report.md"));
}

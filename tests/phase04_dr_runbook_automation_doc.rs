use std::fs;

#[test]
fn phase04_dr_runbook_doc_covers_evacuation_cutover_rejoin_and_script_entrypoint() {
    let doc = fs::read_to_string("docs/phase04-dr-runbook-automation.md")
        .expect("phase04 dr runbook automation doc should exist");

    assert!(doc.contains("# Phase 04 DR Runbook Automation"));
    assert!(doc.contains("Region evacuation"));
    assert!(doc.contains("Traffic cutover"));
    assert!(doc.contains("Region rejoin"));
    assert!(doc.contains("scripts/phase04-dr-runbook-dry-run.sh"));
    assert!(doc.contains("phase04_dr_runbook_automation.rs"));
    assert!(doc.contains("phase04_region_registry_health_dissemination.rs"));
    assert!(doc.contains("phase04_weighted_routing_strategy.rs"));
    assert!(doc.contains("bash scripts/phase04-dr-runbook-dry-run.sh"));
    assert!(doc.contains("phase04-dr-runbook-dry-run-report.md"));
}

#[test]
fn operator_runbook_links_phase04_dr_runbook_automation_doc() {
    let runbook =
        fs::read_to_string("docs/operator-runbook.md").expect("operator runbook should exist");
    assert!(runbook.contains("docs/phase04-dr-runbook-automation.md"));
}

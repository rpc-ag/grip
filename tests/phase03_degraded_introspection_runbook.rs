use std::fs;

#[test]
fn phase03_degraded_introspection_runbook_covers_detection_response_and_dry_run() {
    let doc = fs::read_to_string("docs/phase03-degraded-introspection-runbook.md")
        .expect("phase03 degraded introspection runbook should exist");

    assert!(doc.contains("# Phase 03 Degraded Introspection Runbook"));
    assert!(doc.contains("phase03_degraded_mode_entry"));
    assert!(doc.contains("phase03_degraded_mode_state"));
    assert!(doc.contains("grip_decode_error_malformed_total"));
    assert!(doc.contains("grip_decode_error_unsupported_version_total"));
    assert!(doc.contains("grip_decode_error_limit_exceeded_total"));
    assert!(doc.contains("grip_decode_error_internal_total"));
    assert!(doc.contains("scripts/phase03-synthetic-alert-drill.sh"));
    assert!(doc.contains("scripts/phase03-degraded-introspection-oncall-dry-run.sh"));
    assert!(doc.contains("phase03-degraded-introspection-oncall-dry-run-report.md"));
    assert!(doc.contains("Dry-run date: `2026-02-16`"));
}

#[test]
fn operator_runbook_links_phase03_degraded_introspection_runbook() {
    let runbook =
        fs::read_to_string("docs/operator-runbook.md").expect("operator runbook should exist");

    assert!(runbook.contains("docs/phase03-degraded-introspection-runbook.md"));
}

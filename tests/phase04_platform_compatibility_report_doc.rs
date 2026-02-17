use std::fs;

#[test]
fn phase04_platform_compatibility_report_doc_covers_migration_scenarios_and_known_gaps() {
    let doc = fs::read_to_string("docs/phase04-platform-compatibility-report.md")
        .expect("phase04 platform compatibility report doc should exist");

    assert!(doc.contains("# Phase 04 Platform Compatibility Report"));
    assert!(doc.contains("src/domain/compatibility_profile.rs"));
    assert!(doc.contains("src/domain/compatibility_report.rs"));
    assert!(doc.contains("single-tenant-core"));
    assert!(doc.contains("multi-tenant-custom-domain"));
    assert!(doc.contains("control-api-automation"));
    assert!(doc.contains("status-default-output-mode"));
    assert!(doc.contains("token-lifecycle-api-surface"));
    assert!(doc.contains("custom-domain-binding-flow"));
    assert!(doc.contains("100%"));
    assert!(doc.contains(">=98%"));
    assert!(doc.contains("phase04-platform-compatibility-report.md"));
    assert!(doc.contains("scripts/phase04-platform-compatibility-report-check.sh"));
}

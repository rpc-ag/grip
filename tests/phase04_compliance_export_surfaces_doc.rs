use std::fs;

#[test]
fn phase04_compliance_export_doc_covers_stream_snapshot_and_retention_contract() {
    let doc = fs::read_to_string("docs/phase04-compliance-export-surfaces.md")
        .expect("phase04 compliance export doc should exist");

    assert!(doc.contains("# Phase 04 Compliance Export Surfaces"));
    assert!(doc.contains("Audit stream ingestion"));
    assert!(doc.contains("Signed audit snapshots"));
    assert!(doc.contains("Retention controls"));
    assert!(doc.contains("src/domain/compliance_export.rs"));
    assert!(doc.contains("ComplianceExportStore"));
    assert!(doc.contains("SignedAuditSnapshot"));
    assert!(doc.contains("RetentionControls"));
    assert!(doc.contains("audit_stream_since"));
    assert!(doc.contains("verify_snapshot"));
    assert!(doc.contains(
        "cargo test --test phase04_compliance_export_surfaces --test phase04_compliance_export_surfaces_doc -- --test-threads=1"
    ));
}

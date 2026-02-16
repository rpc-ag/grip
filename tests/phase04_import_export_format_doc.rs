use std::fs;

#[test]
fn phase04_import_export_format_doc_covers_schema_versioning_and_forward_compatibility_notes() {
    let doc = fs::read_to_string("docs/phase04-import-export-format.md")
        .expect("phase04 import/export format doc should exist");

    assert!(doc.contains("# Phase 04 Import/Export Format"));
    assert!(doc.contains("schema_version"));
    assert!(doc.contains("config_schema_version"));
    assert!(doc.contains("grip.migration.import_export"));
    assert!(doc.contains("v1.0"));
    assert!(doc.contains("ForwardCompatibilityNote::NewerSchemaMinorVersion"));
    assert!(doc.contains("ForwardCompatibilityNote::NewerConfigSchemaVersion"));
    assert!(doc.contains("ForwardCompatibilityNote::IgnoredExtensionField"));
    assert!(doc.contains("ImportExportFormat::import_bundle"));
    assert!(doc.contains(
        "cargo test --test phase04_import_export_format --test phase04_import_export_format_doc -- --test-threads=1"
    ));
}

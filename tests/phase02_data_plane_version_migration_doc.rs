use std::fs;

#[test]
fn phase02_data_plane_version_migration_doc_covers_matrix_and_reject_path() {
    let doc = fs::read_to_string("docs/data-plane-metadata-schema.md")
        .expect("data-plane metadata schema doc should exist");

    assert!(doc.contains("Compatibility Matrix"));
    assert!(doc.contains("UnsupportedSchemaVersion"));
    assert!(doc.contains("data_plane_version_migration_matrix_accepts_only_current_schema"));
    assert!(doc.contains("unsupported_schema_rejection_is_deterministic_across_retries"));
}

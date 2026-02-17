use std::fs;

#[test]
fn data_plane_metadata_schema_doc_covers_version_matrix_and_failure_modes() {
    let doc = fs::read_to_string("docs/data-plane-metadata-schema.md")
        .expect("data-plane metadata schema doc should exist");

    assert!(doc.contains("# Data-Plane Metadata Schema (rkyv + bytecheck)"));
    assert!(doc.contains("DATA_PLANE_HEADER_SCHEMA_VERSION = 1"));
    assert!(doc.contains("Compatibility Matrix"));
    assert!(doc.contains("UnsupportedSchemaVersion"));
    assert!(doc.contains("InvalidArchive"));
    assert!(doc.contains("PayloadLengthOverflow"));
    assert!(doc.contains("metadata_header_compatibility_rejects_unsupported_versions"));
    assert!(doc.contains("data_plane_version_migration_matrix_accepts_only_current_schema"));
    assert!(doc.contains("unsupported_schema_rejection_is_deterministic_across_retries"));
}

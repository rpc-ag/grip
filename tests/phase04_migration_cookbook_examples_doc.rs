use std::fs;

#[test]
fn phase04_migration_cookbook_doc_covers_single_and_multi_tenant_examples() {
    let doc = fs::read_to_string("docs/phase04-migration-cookbook.md")
        .expect("phase04 migration cookbook doc should exist");

    assert!(doc.contains("# Phase 04 Migration Cookbook Examples"));
    assert!(doc.contains("single-tenant operators"));
    assert!(doc.contains("multi-tenant operators"));
    assert!(doc.contains("MigrationAssistant::dry_run_validate"));
    assert!(doc.contains("ImportExportFormat::export_to_json"));
    assert!(doc.contains("migration_cookbook::cookbook_examples"));
    assert!(doc.contains("custom-domain-binding-flow"));
    assert!(doc.contains("format_kind = \"grip.migration.import_export\""));
    assert!(doc.contains("schema_version = \"v1.0\""));
    assert!(doc.contains("config_schema_version = \"v1\""));
    assert!(doc.contains(
        "cargo test --test phase04_migration_cookbook_examples --test phase04_migration_cookbook_examples_doc -- --test-threads=1"
    ));
}

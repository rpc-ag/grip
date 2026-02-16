use std::fs;

#[test]
fn phase04_migration_assistant_doc_covers_translation_and_dry_run_contract() {
    let doc = fs::read_to_string("docs/phase04-migration-assistant.md")
        .expect("phase04 migration assistant doc should exist");

    assert!(doc.contains("# Phase 04 Migration Assistant"));
    assert!(doc.contains("`http`"));
    assert!(doc.contains("`tcp`"));
    assert!(doc.contains("schema version `v1`"));
    assert!(doc.contains("MigrationAssistant::translate"));
    assert!(doc.contains("MigrationAssistant::dry_run_validate"));
    assert!(doc.contains("would_mutate_target"));
    assert!(doc.contains("status-default-output-mode"));
    assert!(doc.contains("token-lifecycle-api-surface"));
    assert!(doc.contains("custom-domain-binding-flow"));
    assert!(doc.contains(
        "cargo test --test phase04_migration_assistant --test phase04_migration_assistant_doc -- --test-threads=1"
    ));
}

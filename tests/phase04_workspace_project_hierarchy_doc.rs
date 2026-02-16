use std::fs;

#[test]
fn phase04_workspace_project_hierarchy_doc_covers_model_contract_and_verification() {
    let doc = fs::read_to_string("docs/phase04-workspace-project-hierarchy.md")
        .expect("phase04 workspace/project hierarchy doc should exist");

    assert!(doc.contains("# Phase 04 Workspace/Project Hierarchy Model"));
    assert!(doc.contains("src/domain/workspace_hierarchy.rs"));
    assert!(doc.contains("TenantId"));
    assert!(doc.contains("WorkspaceId"));
    assert!(doc.contains("ProjectId"));
    assert!(doc.contains("Ownership links are immutable"));
    assert!(doc.contains("workspace cannot move to another tenant"));
    assert!(doc.contains("project cannot move to another workspace"));
    assert!(doc.contains(
        "cargo test --test phase04_workspace_project_hierarchy --test phase04_workspace_project_hierarchy_doc -- --test-threads=1"
    ));
}

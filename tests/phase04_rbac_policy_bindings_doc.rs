use std::fs;

#[test]
fn phase04_rbac_policy_bindings_doc_covers_templates_custom_rules_and_audit_contract() {
    let doc = fs::read_to_string("docs/phase04-rbac-policy-bindings.md")
        .expect("phase04 rbac/policy bindings doc should exist");

    assert!(doc.contains("# Phase 04 RBAC Role Templates and Policy Bindings"));
    assert!(doc.contains("WorkspaceOwner"));
    assert!(doc.contains("WorkspaceAdmin"));
    assert!(doc.contains("ProjectMaintainer"));
    assert!(doc.contains("ProjectViewer"));
    assert!(doc.contains("src/domain/rbac.rs"));
    assert!(doc.contains("PolicyEffect::Allow"));
    assert!(doc.contains("PolicyEffect::Deny"));
    assert!(doc.contains("RbacAuditEvent"));
    assert!(doc.contains("BindRoleTemplate"));
    assert!(doc.contains("BindCustomPolicy"));
    assert!(doc.contains(
        "cargo test --test phase04_rbac_policy_bindings --test phase04_rbac_policy_bindings_doc -- --test-threads=1"
    ));
}

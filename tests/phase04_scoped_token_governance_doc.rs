use std::fs;

#[test]
fn phase04_scoped_token_governance_doc_covers_scope_expiry_rotation_and_audit_contract() {
    let doc = fs::read_to_string("docs/phase04-scoped-token-governance.md")
        .expect("phase04 scoped token governance doc should exist");

    assert!(doc.contains("# Phase 04 Scoped Token Governance"));
    assert!(doc.contains("TokenScope::Workspace(WorkspaceId)"));
    assert!(doc.contains("TokenScope::Project(ProjectId)"));
    assert!(doc.contains("TokenExpiryPolicy"));
    assert!(doc.contains("TokenGovernanceStore"));
    assert!(doc.contains("TokenState::Rotated"));
    assert!(doc.contains("TokenAuditEvent"));
    assert!(doc.contains("Issue"));
    assert!(doc.contains("Rotate"));
    assert!(doc.contains("Revoke"));
    assert!(doc.contains("src/domain/token_governance.rs"));
    assert!(doc.contains(
        "cargo test --test phase04_scoped_token_governance --test phase04_scoped_token_governance_doc -- --test-threads=1"
    ));
}

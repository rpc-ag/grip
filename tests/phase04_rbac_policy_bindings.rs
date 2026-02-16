use grip::domain::id::{ProjectId, WorkspaceId};
use grip::domain::rbac::{
    AuditAction, BindingScope, CustomPolicyRule, Permission, PolicyEffect, RbacError,
    RbacPolicyStore, RoleTemplate,
};

#[test]
fn role_templates_define_expected_permission_sets() {
    let owner_permissions = RoleTemplate::WorkspaceOwner.permissions();
    assert!(owner_permissions.contains(&Permission::WorkspaceRead));
    assert!(owner_permissions.contains(&Permission::WorkspaceWrite));
    assert!(owner_permissions.contains(&Permission::ProjectRead));
    assert!(owner_permissions.contains(&Permission::ProjectWrite));
    assert!(owner_permissions.contains(&Permission::PolicyManage));
    assert!(owner_permissions.contains(&Permission::TokenManage));
    assert!(owner_permissions.contains(&Permission::AuditRead));

    let viewer_permissions = RoleTemplate::ProjectViewer.permissions();
    assert_eq!(viewer_permissions, &[Permission::ProjectRead]);
}

#[test]
fn custom_policy_bindings_override_template_permissions_with_deny_precedence() {
    let mut store = RbacPolicyStore::default();
    let workspace = WorkspaceId::try_from(501_u64).expect("workspace id should be valid");
    let scope = BindingScope::Workspace(workspace);

    store
        .bind_role_template("alice", scope, RoleTemplate::WorkspaceAdmin)
        .expect("template binding should succeed");

    assert!(store.is_allowed("alice", scope, Permission::WorkspaceWrite));

    store
        .bind_custom_policy(
            "alice",
            scope,
            vec![
                CustomPolicyRule {
                    permission: Permission::WorkspaceWrite,
                    effect: PolicyEffect::Deny,
                },
                CustomPolicyRule {
                    permission: Permission::TokenManage,
                    effect: PolicyEffect::Allow,
                },
            ],
        )
        .expect("custom policy binding should succeed");

    assert!(
        !store.is_allowed("alice", scope, Permission::WorkspaceWrite),
        "custom deny must override template allow"
    );
    assert!(
        store.is_allowed("alice", scope, Permission::TokenManage),
        "custom allow should grant permission not present in template"
    );
}

#[test]
fn binding_operations_emit_audit_log_entries() {
    let mut store = RbacPolicyStore::default();
    let project = ProjectId::try_from(601_u64).expect("project id should be valid");
    let scope = BindingScope::Project(project);

    let missing_template_binding = store.bind_custom_policy(
        "bob",
        scope,
        vec![CustomPolicyRule {
            permission: Permission::ProjectWrite,
            effect: PolicyEffect::Allow,
        }],
    );
    assert!(matches!(
        missing_template_binding,
        Err(RbacError::MissingRoleTemplateBinding)
    ));

    store
        .bind_role_template("bob", scope, RoleTemplate::ProjectMaintainer)
        .expect("template binding should succeed");
    store
        .bind_custom_policy(
            "bob",
            scope,
            vec![CustomPolicyRule {
                permission: Permission::ProjectWrite,
                effect: PolicyEffect::Allow,
            }],
        )
        .expect("custom policy binding should succeed");

    let audit = store.audit_log();
    assert_eq!(audit.len(), 2);
    assert_eq!(audit[0].action, AuditAction::BindRoleTemplate);
    assert_eq!(audit[0].principal_id, "bob");
    assert_eq!(audit[1].action, AuditAction::BindCustomPolicy);
    assert_eq!(audit[1].principal_id, "bob");
}

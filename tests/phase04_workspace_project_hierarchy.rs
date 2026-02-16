use grip::domain::id::{ProjectId, TenantId, WorkspaceId};
use grip::domain::workspace_hierarchy::{HierarchyError, WorkspaceHierarchy};

#[test]
fn workspace_and_project_hierarchy_enforces_immutable_ownership_relationships() {
    let mut hierarchy = WorkspaceHierarchy::default();

    let tenant_a = TenantId::try_from(100_u64).expect("tenant id should be valid");
    let tenant_b = TenantId::try_from(200_u64).expect("tenant id should be valid");
    let workspace_a = WorkspaceId::try_from(300_u64).expect("workspace id should be valid");
    let workspace_b = WorkspaceId::try_from(301_u64).expect("workspace id should be valid");
    let workspace_unknown = WorkspaceId::try_from(302_u64).expect("workspace id should be valid");
    let project = ProjectId::try_from(400_u64).expect("project id should be valid");

    let unknown_tenant_result = hierarchy.register_workspace(workspace_a, tenant_a);
    assert!(matches!(
        unknown_tenant_result,
        Err(HierarchyError::UnknownTenant {
            workspace_id,
            tenant_id
        }) if workspace_id == workspace_a && tenant_id == tenant_a
    ));

    hierarchy.register_tenant(tenant_a);
    hierarchy.register_tenant(tenant_b);

    let registered_workspace = hierarchy
        .register_workspace(workspace_a, tenant_a)
        .expect("workspace should register for known tenant");
    assert_eq!(registered_workspace.workspace_id(), workspace_a);
    assert_eq!(registered_workspace.tenant_id(), tenant_a);

    let idempotent_workspace = hierarchy
        .register_workspace(workspace_a, tenant_a)
        .expect("same workspace ownership should remain idempotent");
    assert_eq!(idempotent_workspace, registered_workspace);

    let workspace_reparent_attempt = hierarchy.register_workspace(workspace_a, tenant_b);
    assert!(matches!(
        workspace_reparent_attempt,
        Err(HierarchyError::WorkspaceOwnershipImmutable {
            workspace_id,
            existing_tenant_id,
            requested_tenant_id
        }) if workspace_id == workspace_a
            && existing_tenant_id == tenant_a
            && requested_tenant_id == tenant_b
    ));

    hierarchy
        .register_workspace(workspace_b, tenant_b)
        .expect("secondary workspace should register for tenant_b");

    let unknown_workspace_project = hierarchy.register_project(project, workspace_unknown);
    assert!(matches!(
        unknown_workspace_project,
        Err(HierarchyError::UnknownWorkspace {
            project_id,
            workspace_id
        }) if project_id == project && workspace_id == workspace_unknown
    ));

    hierarchy
        .register_project(project, workspace_b)
        .expect("project should register when workspace exists");

    let project_node = hierarchy
        .project(project)
        .expect("registered project should be queryable");
    assert_eq!(project_node.workspace_id(), workspace_b);
    assert_eq!(project_node.tenant_id(), tenant_b);

    let project_reparent_attempt = hierarchy.register_project(project, workspace_a);
    assert!(matches!(
        project_reparent_attempt,
        Err(HierarchyError::ProjectOwnershipImmutable {
            project_id,
            existing_workspace_id,
            requested_workspace_id
        }) if project_id == project
            && existing_workspace_id == workspace_b
            && requested_workspace_id == workspace_a
    ));
}

use crate::domain::id::{ProjectId, TenantId, WorkspaceId};
use std::collections::HashMap;
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkspaceNode {
    workspace_id: WorkspaceId,
    tenant_id: TenantId,
}

impl WorkspaceNode {
    pub fn new(workspace_id: WorkspaceId, tenant_id: TenantId) -> Self {
        Self {
            workspace_id,
            tenant_id,
        }
    }

    pub fn workspace_id(self) -> WorkspaceId {
        self.workspace_id
    }

    pub fn tenant_id(self) -> TenantId {
        self.tenant_id
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProjectNode {
    project_id: ProjectId,
    workspace_id: WorkspaceId,
    tenant_id: TenantId,
}

impl ProjectNode {
    fn new(project_id: ProjectId, workspace_id: WorkspaceId, tenant_id: TenantId) -> Self {
        Self {
            project_id,
            workspace_id,
            tenant_id,
        }
    }

    pub fn project_id(self) -> ProjectId {
        self.project_id
    }

    pub fn workspace_id(self) -> WorkspaceId {
        self.workspace_id
    }

    pub fn tenant_id(self) -> TenantId {
        self.tenant_id
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum HierarchyError {
    #[error("workspace `{workspace_id:?}` references unknown tenant `{tenant_id:?}`")]
    UnknownTenant {
        workspace_id: WorkspaceId,
        tenant_id: TenantId,
    },
    #[error("project `{project_id:?}` references unknown workspace `{workspace_id:?}`")]
    UnknownWorkspace {
        project_id: ProjectId,
        workspace_id: WorkspaceId,
    },
    #[error(
        "workspace `{workspace_id:?}` tenant ownership is immutable (existing `{existing_tenant_id:?}`, requested `{requested_tenant_id:?}`)"
    )]
    WorkspaceOwnershipImmutable {
        workspace_id: WorkspaceId,
        existing_tenant_id: TenantId,
        requested_tenant_id: TenantId,
    },
    #[error(
        "project `{project_id:?}` workspace ownership is immutable (existing `{existing_workspace_id:?}`, requested `{requested_workspace_id:?}`)"
    )]
    ProjectOwnershipImmutable {
        project_id: ProjectId,
        existing_workspace_id: WorkspaceId,
        requested_workspace_id: WorkspaceId,
    },
}

#[derive(Debug, Default, Clone)]
pub struct WorkspaceHierarchy {
    tenants: HashMap<TenantId, ()>,
    workspaces: HashMap<WorkspaceId, WorkspaceNode>,
    projects: HashMap<ProjectId, ProjectNode>,
}

impl WorkspaceHierarchy {
    pub fn register_tenant(&mut self, tenant_id: TenantId) {
        self.tenants.insert(tenant_id, ());
    }

    pub fn register_workspace(
        &mut self,
        workspace_id: WorkspaceId,
        tenant_id: TenantId,
    ) -> Result<WorkspaceNode, HierarchyError> {
        if !self.tenants.contains_key(&tenant_id) {
            return Err(HierarchyError::UnknownTenant {
                workspace_id,
                tenant_id,
            });
        }

        if let Some(existing) = self.workspaces.get(&workspace_id).copied() {
            if existing.tenant_id != tenant_id {
                return Err(HierarchyError::WorkspaceOwnershipImmutable {
                    workspace_id,
                    existing_tenant_id: existing.tenant_id,
                    requested_tenant_id: tenant_id,
                });
            }
            return Ok(existing);
        }

        let node = WorkspaceNode::new(workspace_id, tenant_id);
        self.workspaces.insert(workspace_id, node);
        Ok(node)
    }

    pub fn register_project(
        &mut self,
        project_id: ProjectId,
        workspace_id: WorkspaceId,
    ) -> Result<ProjectNode, HierarchyError> {
        let workspace =
            self.workspaces
                .get(&workspace_id)
                .copied()
                .ok_or(HierarchyError::UnknownWorkspace {
                    project_id,
                    workspace_id,
                })?;

        if let Some(existing) = self.projects.get(&project_id).copied() {
            if existing.workspace_id != workspace_id {
                return Err(HierarchyError::ProjectOwnershipImmutable {
                    project_id,
                    existing_workspace_id: existing.workspace_id,
                    requested_workspace_id: workspace_id,
                });
            }
            return Ok(existing);
        }

        let node = ProjectNode::new(project_id, workspace_id, workspace.tenant_id);
        self.projects.insert(project_id, node);
        Ok(node)
    }

    pub fn workspace(&self, workspace_id: WorkspaceId) -> Option<WorkspaceNode> {
        self.workspaces.get(&workspace_id).copied()
    }

    pub fn project(&self, project_id: ProjectId) -> Option<ProjectNode> {
        self.projects.get(&project_id).copied()
    }
}

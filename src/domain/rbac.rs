use crate::domain::id::{ProjectId, WorkspaceId};
use std::collections::HashMap;
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Permission {
    WorkspaceRead,
    WorkspaceWrite,
    ProjectRead,
    ProjectWrite,
    PolicyManage,
    TokenManage,
    AuditRead,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RoleTemplate {
    WorkspaceOwner,
    WorkspaceAdmin,
    ProjectMaintainer,
    ProjectViewer,
}

impl RoleTemplate {
    pub fn permissions(self) -> &'static [Permission] {
        match self {
            Self::WorkspaceOwner => &[
                Permission::WorkspaceRead,
                Permission::WorkspaceWrite,
                Permission::ProjectRead,
                Permission::ProjectWrite,
                Permission::PolicyManage,
                Permission::TokenManage,
                Permission::AuditRead,
            ],
            Self::WorkspaceAdmin => &[
                Permission::WorkspaceRead,
                Permission::WorkspaceWrite,
                Permission::ProjectRead,
                Permission::ProjectWrite,
                Permission::PolicyManage,
                Permission::AuditRead,
            ],
            Self::ProjectMaintainer => &[Permission::ProjectRead, Permission::ProjectWrite],
            Self::ProjectViewer => &[Permission::ProjectRead],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BindingScope {
    Workspace(WorkspaceId),
    Project(ProjectId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolicyEffect {
    Allow,
    Deny,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CustomPolicyRule {
    pub permission: Permission,
    pub effect: PolicyEffect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditAction {
    BindRoleTemplate,
    BindCustomPolicy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RbacAuditEvent {
    pub action: AuditAction,
    pub principal_id: String,
    pub scope: BindingScope,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RoleBinding {
    role_template: RoleTemplate,
    custom_rules: Vec<CustomPolicyRule>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum RbacError {
    #[error("principal id must be non-empty")]
    InvalidPrincipalId,
    #[error("custom policy binding requires an existing role template binding")]
    MissingRoleTemplateBinding,
}

#[derive(Debug, Default, Clone)]
pub struct RbacPolicyStore {
    bindings: HashMap<(String, BindingScope), RoleBinding>,
    audit_log: Vec<RbacAuditEvent>,
}

impl RbacPolicyStore {
    pub fn bind_role_template(
        &mut self,
        principal_id: impl AsRef<str>,
        scope: BindingScope,
        role_template: RoleTemplate,
    ) -> Result<(), RbacError> {
        let principal_id = validate_principal_id(principal_id.as_ref())?.to_string();
        let key = (principal_id.clone(), scope);
        let binding = self.bindings.entry(key).or_insert(RoleBinding {
            role_template,
            custom_rules: Vec::new(),
        });
        binding.role_template = role_template;

        self.audit_log.push(RbacAuditEvent {
            action: AuditAction::BindRoleTemplate,
            principal_id,
            scope,
            detail: format!("role_template={role_template:?}"),
        });
        Ok(())
    }

    pub fn bind_custom_policy(
        &mut self,
        principal_id: impl AsRef<str>,
        scope: BindingScope,
        custom_rules: Vec<CustomPolicyRule>,
    ) -> Result<(), RbacError> {
        let principal_id = validate_principal_id(principal_id.as_ref())?.to_string();
        let key = (principal_id.clone(), scope);
        let binding = self
            .bindings
            .get_mut(&key)
            .ok_or(RbacError::MissingRoleTemplateBinding)?;
        binding.custom_rules = custom_rules;

        self.audit_log.push(RbacAuditEvent {
            action: AuditAction::BindCustomPolicy,
            principal_id,
            scope,
            detail: format!("rules={}", binding.custom_rules.len()),
        });
        Ok(())
    }

    pub fn is_allowed(
        &self,
        principal_id: impl AsRef<str>,
        scope: BindingScope,
        permission: Permission,
    ) -> bool {
        let Ok(principal_id) = validate_principal_id(principal_id.as_ref()) else {
            return false;
        };

        let Some(binding) = self.bindings.get(&(principal_id.to_string(), scope)) else {
            return false;
        };

        for rule in &binding.custom_rules {
            if rule.permission == permission && matches!(rule.effect, PolicyEffect::Deny) {
                return false;
            }
        }
        for rule in &binding.custom_rules {
            if rule.permission == permission && matches!(rule.effect, PolicyEffect::Allow) {
                return true;
            }
        }

        binding.role_template.permissions().contains(&permission)
    }

    pub fn audit_log(&self) -> &[RbacAuditEvent] {
        &self.audit_log
    }
}

fn validate_principal_id(principal_id: &str) -> Result<&str, RbacError> {
    let trimmed = principal_id.trim();
    if trimmed.is_empty() {
        return Err(RbacError::InvalidPrincipalId);
    }
    Ok(trimmed)
}

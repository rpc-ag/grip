# Phase 04 RBAC Role Templates and Policy Bindings

This document defines the Phase 04 Track A baseline for RBAC role templates, custom policy
bindings, and audit logging.

## Role templates

- `WorkspaceOwner`
- `WorkspaceAdmin`
- `ProjectMaintainer`
- `ProjectViewer`

Template permissions are defined in `src/domain/rbac.rs` via `RoleTemplate::permissions()`.

## Custom policy bindings

- Scope types:
  - `BindingScope::Workspace(WorkspaceId)`
  - `BindingScope::Project(ProjectId)`
- Custom rules are explicit per permission with effect:
  - `PolicyEffect::Allow`
  - `PolicyEffect::Deny`
- Evaluation order:
  - custom `Deny` rules win first
  - then custom `Allow` rules
  - then template permissions

## Audit logging

- Binding operations emit `RbacAuditEvent` records with:
  - action (`BindRoleTemplate` / `BindCustomPolicy`)
  - `principal_id`
  - `scope`
  - operation detail

## Verification

```bash
cargo test --test phase04_rbac_policy_bindings --test phase04_rbac_policy_bindings_doc -- --test-threads=1
```

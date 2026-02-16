# Phase 04 Workspace/Project Hierarchy Model

This document defines the baseline workspace/project hierarchy model for Phase 04 Track A.

## Model contract

- Tenants are top-level ownership roots.
- Workspaces belong to exactly one tenant.
- Projects belong to exactly one workspace and inherit its tenant ownership.
- Ownership links are immutable after initial registration:
  - a workspace cannot move to another tenant
  - a project cannot move to another workspace

## Implementation

- Model module: `src/domain/workspace_hierarchy.rs`
- Typed IDs:
  - `TenantId`
  - `WorkspaceId`
  - `ProjectId`

## Enforcement behavior

- Registering a workspace for an unknown tenant is rejected.
- Registering a project for an unknown workspace is rejected.
- Re-registering the same workspace/project with the same parent is idempotent.
- Re-registering with a different parent returns immutable ownership errors.

## Verification

```bash
cargo test --test phase04_workspace_project_hierarchy --test phase04_workspace_project_hierarchy_doc -- --test-threads=1
```

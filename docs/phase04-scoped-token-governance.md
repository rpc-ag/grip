# Phase 04 Scoped Token Governance

This document defines the baseline scoped token issuance workflow for Phase 04 Track A.

## Scope model

- `TokenScope::Workspace(WorkspaceId)`
- `TokenScope::Project(ProjectId)`

Tokens are authorized only for their bound scope.

## Expiry policy

- Policy type: `TokenExpiryPolicy`
- Enforced fields:
  - `max_ttl`
  - `default_ttl`
  - `rotation_interval`
- Issuance rejects:
  - empty principal IDs
  - requested TTLs outside policy bounds

## Automatic rotation workflow

- Store: `TokenGovernanceStore`
- Rotation trigger:
  - active token
  - not expired
  - `now >= next_rotation_at`
- Rotation behavior:
  - issue replacement token with policy default TTL
  - mark previous token as `TokenState::Rotated`
  - emit rotation audit event

## Audit trail

- `TokenAuditEvent` records:
  - `Issue`
  - `Rotate`
  - `Revoke`

## Implementation

- `src/domain/token_governance.rs`

## Verification

```bash
cargo test --test phase04_scoped_token_governance --test phase04_scoped_token_governance_doc -- --test-threads=1
```

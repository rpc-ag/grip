# Phase 04 Control-Plane API Contract Closure

This closure verifies and closes two Phase 04 target-state Definition-of-Done items:

- `25` operator-facing errors expose structured codes and remediation text
- `28` all mutating control-plane APIs require idempotency keys and dedup retention/expiry policy

## Implementation anchors

- API-layer enforcement:
  - `src/control_api/mod.rs`
  - `docs/control-api-v1.md`
- Shared idempotency/dedup policy model:
  - `src/domain/control_plane_idempotency.rs`
  - `docs/phase04-control-plane-idempotency.md`
- Error-surface taxonomy:
  - `docs/mvp-error-taxonomy.md`
  - `tests/error_taxonomy.rs`
  - `tests/error_taxonomy_doc.rs`

## Contract highlights

- `POST /v1/tunnels` and `DELETE /v1/tunnels/:tunnel_id` require `Idempotency-Key`.
- Same key + same normalized payload replays prior mutation response.
- Same key + different normalized payload returns conflict (`409`).
- Control-plane API error responses preserve stable `CONTROL_*` codes and remediation help text.
- Operator-facing diagnostic codes remain stable in `grip::control_api::*`.

## Verification suite

- `control_api`
- `control_api_contract`
- `phase04_control_plane_idempotency`
- `phase04_control_plane_idempotency_doc`
- `error_taxonomy`
- `error_taxonomy_doc`
- `phase04_control_plane_api_contract_closure_doc`
- `phase04_control_plane_api_contract_closure_runner`

## Runner

- `scripts/phase04-control-plane-api-contract-check.sh`

```bash
bash scripts/phase04-control-plane-api-contract-check.sh
```

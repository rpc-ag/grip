# Phase 04 Control-Plane Idempotency Model

This document defines the Phase 04 Track A control-plane idempotency baseline.

## Inputs

- `RequestId` on every mutating control-plane request.
- idempotency key on every mutating control-plane request.
- normalized payload string used for deterministic dedup matching.

## Fixed semantics

- Dedup retention window is `24h` by default.
- Same idempotency key + same normalized payload:
  - replay the prior response without re-running mutation logic.
- Same idempotency key + different normalized payload:
  - reject as conflict (`409`).

## Implementation

- `src/domain/control_plane_idempotency.rs`
- Primary types:
  - `ControlPlaneIdempotencyStore`
  - `IdempotencyResolution`
  - `ControlPlaneIdempotencyError`
  - `ControlPlaneResponse`
  - `RequestId` (`src/domain/id.rs`)

## Behavior contract

- `execute_mutation` prunes expired dedup records before lookup.
- `execute_mutation` returns:
  - `IdempotencyResolution::Executed` for new keys in the active window.
  - `IdempotencyResolution::Replayed` for same key + same normalized payload.
- payload mismatch returns `ControlPlaneIdempotencyError::PayloadMismatchConflict` and maps to HTTP `409` via `http_status_code`.

## Verification

```bash
cargo test --test phase04_control_plane_idempotency --test phase04_control_plane_idempotency_doc -- --test-threads=1
```

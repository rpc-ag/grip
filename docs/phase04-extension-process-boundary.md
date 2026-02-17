# Phase 04 Extension Process-Boundary Contract

Phase 04 extension execution uses a process-boundary IPC contract with enforced sandbox and quota policies.

## Contract identity

- format kind: `grip.extensibility.process_boundary_contract`
- schema version: `v1.0`
- IPC transport: `unix_domain_socket`

## Required IPC message kinds

- `invoke_hook`
- `hook_result`
- `heartbeat`
- `shutdown`
- `audit_event`

## Sandbox guarantees

- out-of-process execution is mandatory
- deny-by-default network egress is mandatory
- kill-on-timeout is mandatory
- signed package verification is mandatory
- capability grants are mandatory
- per-invocation audit logging is mandatory

## Quota defaults

- cpu limit: `20%`
- memory limit: `128 MiB`
- `policy_eval <= 250ms`
- other hooks <= 1s

These defaults align with Phase 04 CTO extension security and reliability constraints.

## Implementation

- `src/domain/extension_process_boundary.rs`
  - `ExtensionProcessBoundaryFormat::default_contract`
  - `ExtensionProcessBoundaryFormat::verify_contract`
  - `ExtensionProcessBoundaryFormat::evaluate_observation`
  - `ExtensionProcessBoundaryFormat::export_to_json`
  - `ExtensionProcessBoundaryFormat::import_from_json`

## Verification artifacts

- `scripts/phase04-extension-process-boundary-check.sh`
- generated artifacts:
  - `ci-artifacts/phase04-extension-process/phase04-extension-process-contract.json`
  - `ci-artifacts/phase04-extension-process/phase04-extension-process-summary.md`
  - `ci-artifacts/phase04-extension-process/phase04-extension-process-tests.log`

## Verification

```bash
cargo test --test phase04_extension_process_boundary --test phase04_extension_process_boundary_runner --test phase04_extension_process_boundary_doc -- --test-threads=1
bash scripts/phase04-extension-process-boundary-check.sh
```

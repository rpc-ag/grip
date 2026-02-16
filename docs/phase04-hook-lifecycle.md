# Phase 04 Versioned Hook Lifecycle

Phase 04 defines a versioned hook lifecycle contract for extensibility.

## Contract identity

- format kind: `grip.extensibility.hook_lifecycle`
- schema version: `v1.0`

## Required hook set

- `pre_auth`
- `post_auth`
- `policy_eval`
- `endpoint_lifecycle`

All hooks are required exactly once in the lifecycle spec.

## Timeout and failure defaults

- `policy_eval <= 250ms`
- other hooks <= 1s
- timeout/error handling uses explicit failure mode per hook entry.

These defaults align with CTO Phase 04 extension execution budgets.

## Implementation

- `src/domain/hook_lifecycle.rs`
  - `HookLifecycleSpecFormat::default_spec`
  - `HookLifecycleSpecFormat::verify_spec`
  - `HookLifecycleSpecFormat::export_to_json`
  - `HookLifecycleSpecFormat::import_from_json`

## Verification artifacts

- `scripts/phase04-hook-lifecycle-check.sh`
- generated artifacts:
  - `ci-artifacts/phase04-hook-lifecycle/phase04-hook-lifecycle-spec.json`
  - `ci-artifacts/phase04-hook-lifecycle/phase04-hook-lifecycle-summary.md`
  - `ci-artifacts/phase04-hook-lifecycle/phase04-hook-lifecycle-tests.log`

## Verification

```bash
cargo test --test phase04_hook_lifecycle --test phase04_hook_lifecycle_runner --test phase04_hook_lifecycle_doc -- --test-threads=1
bash scripts/phase04-hook-lifecycle-check.sh
```

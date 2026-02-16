# Phase 04 Migration Assistant (Config Translation + Dry-Run Validation)

This document describes the Phase 04 Track C migration assistant used to translate ngrok-style
tunnel config into Grip config and run dry-run validation with explicit migration deltas.

## Scope

- Translate core tunnel config fields for:
  - `http`
  - `tcp`
- Produce Grip config with schema version `v1`.
- Run dry-run validation that reports compatibility deltas without mutating the current target
  config.

## Implementation

- `src/domain/migration_assistant.rs`
  - `MigrationAssistant`
  - `MigrationAssistant::translate`
  - `MigrationAssistant::dry_run_validate`
  - `MigrationDryRunReport`
  - `MigrationChangeSummary`

## Translation contract

- Tunnel name, protocol, and destination port are preserved.
- Target config schema version is pinned to `v1`.
- Shared wildcard endpoint binding is the default output.
- Custom domain inputs are handled by migration policy:
  - if `allow_custom_domains=true`, custom domain is preserved in the translated target.
  - if `allow_custom_domains=false` (default), custom domain is mapped to shared wildcard and
    reported as `custom-domain-binding-flow`.

## Dry-run contract

- Dry-run validation accepts an immutable current target config and returns:
  - proposed target config
  - change summary (`added`, `updated`, `removed`)
  - `would_mutate_target` boolean
  - known compatibility deltas
- Dry-run does not mutate the provided current target config.

## Known deltas surfaced

- `status-default-output-mode`
- `token-lifecycle-api-surface`
- `custom-domain-binding-flow` (tunnel-scoped when custom domains are deferred)

## Verification

```bash
cargo test --test phase04_migration_assistant --test phase04_migration_assistant_doc -- --test-threads=1
```

# Phase 04 Migration Cookbook Examples

This cookbook provides concrete migration examples for:

- single-tenant operators
- multi-tenant operators

Examples are generated from the runtime migration primitives:

- `MigrationAssistant::dry_run_validate`
- `ImportExportFormat::export_to_json`
- `migration_cookbook::cookbook_examples`

## Single-tenant operator example

Scenario intent:

- Migrate one HTTP app tunnel and one TCP database tunnel.
- Start from an empty Grip target config.
- Produce a dry-run report and a schema-versioned export bundle.

Source tunnel set:

- `web` (`http`, port `3000`)
- `db` (`tcp`, port `5432`)

Expected dry-run behavior:

- `would_mutate_target = true`
- adds new target tunnel records
- includes global compatibility deltas (for status output mode and token lifecycle notes)

## Multi-tenant operator example

Scenario intent:

- Migrate multiple tenant-facing HTTP endpoints plus a shared service tunnel.
- Start from an existing target config to surface add/update/remove deltas.
- Keep dry-run semantics (no mutation of the input target config).

Source tunnel set:

- `tenant-a-api` (`http`, custom domain `tenant-a.example.com`)
- `tenant-b-api` (`http`, custom domain `tenant-b.example.com`)
- `shared-metrics` (`tcp`, port `9100`)

Expected dry-run behavior:

- `would_mutate_target = true`
- change summary includes add/update/remove activity
- tunnel-scoped `custom-domain-binding-flow` deltas are emitted when custom domains are deferred

## Import/export output in cookbook flow

Each cookbook run exports the proposed target config into the schema-versioned envelope:

- `format_kind = "grip.migration.import_export"`
- `schema_version = "v1.0"`
- `config_schema_version = "v1"`

This output is intended for migration handoff and auditable change review before applying updates.

## Verification

```bash
cargo test --test phase04_migration_cookbook_examples --test phase04_migration_cookbook_examples_doc -- --test-threads=1
```

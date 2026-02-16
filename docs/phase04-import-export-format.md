# Phase 04 Import/Export Format (Schema-Versioned)

This document defines the Phase 04 Track C import/export format used by migration workflows.

## Scope

- Add a versioned import/export envelope for migrated tunnel config.
- Support forward-compatible imports when schema major is stable and minor increases.
- Surface explicit forward-compatibility notes for newer schema/config versions and unknown
  extension fields.

## Envelope fields

- `format_kind`: must be `grip.migration.import_export`
- `schema_version`: import/export envelope schema version, currently `v1.0`
- `config_schema_version`: migrated config schema version, currently `v1`
- `tunnels`: exported tunnel records
- `extensions`: optional extension fields ignored by current importer with compatibility notes

## Compatibility rules

- Major version mismatch (`schema_version` major != `1`) is rejected.
- Newer minor version on same major is accepted with note:
  - `ForwardCompatibilityNote::NewerSchemaMinorVersion`
- Newer config schema major is accepted with note:
  - `ForwardCompatibilityNote::NewerConfigSchemaVersion`
- Unknown extension fields are ignored with note per field:
  - `ForwardCompatibilityNote::IgnoredExtensionField`

## Implementation

- `src/domain/import_export_format.rs`
  - `ImportExportFormat::export_bundle`
  - `ImportExportFormat::export_to_json`
  - `ImportExportFormat::import_bundle`
  - `ImportExportFormat::import_from_json`

## Forward-compatibility notes

Importer notes are returned in `ImportExportResult.notes` and should be included in migration
assistant dry-run reports and operator runbooks to keep compatibility behavior transparent.

## Verification

```bash
cargo test --test phase04_import_export_format --test phase04_import_export_format_doc -- --test-threads=1
```

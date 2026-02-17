# Phase 04 Platform Compatibility Report

This report publishes migration-facing compatibility status for Tier-1 parity, migration scenarios,
and known gaps.

## Inputs

- `src/domain/compatibility_profile.rs`
- `src/domain/compatibility_report.rs`
- migration references:
  - `docs/phase04-compatibility-profile.md`
  - `docs/phase04-migration-assistant.md`
  - `docs/phase04-migration-cookbook.md`

## Migration scenarios and known gaps

The published report tracks these explicit migration scenarios:

- `single-tenant-core`
- `multi-tenant-custom-domain`
- `control-api-automation`

Known gaps are expressed by stable IDs:

- `status-default-output-mode`
- `token-lifecycle-api-surface`
- `custom-domain-binding-flow`

## Publication gate

Compatibility report publication is `pass` only when all of the following hold:

- Tier-1 gate passes:
  - `100%` pass on P0 scenarios
  - `>=98%` pass across the full Tier-1 matrix
- all required migration scenarios are present in the report
- no required migration scenario is marked failed

## Output artifact

- `ci-artifacts/phase04-compatibility-report/phase04-platform-compatibility-report.md`

## Implementation and verification

- report builder:
  - `build_platform_compatibility_report`
- report renderer:
  - `render_platform_compatibility_report_markdown`

```bash
cargo test --test phase04_platform_compatibility_report --test phase04_platform_compatibility_report_doc -- --test-threads=1
bash scripts/phase04-platform-compatibility-report-check.sh
```

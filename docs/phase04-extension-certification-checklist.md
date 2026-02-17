# Phase 04 Extension Certification Checklist

Phase 04 defines a certification checklist covering security, latency, and resource profile requirements before an extension can be promoted.

## Report identity

- format kind: `grip.extensibility.certification_report`
- schema version: `v1.0`

## Checklist areas

### Security

- signed package verification is required
- explicit capability grants are required
- deny-by-default network egress is required
- per-invocation audit events are required

### Latency

- `policy_eval <= 250ms`
- other hooks <= 1s

### Resource profile

- cpu <= 20%
- memory <= 128 MiB
- timeout breaches kill the worker process

## Implementation

- `src/domain/extension_certification.rs`
  - `ExtensionCertificationFormat::evaluate`
  - `ExtensionCertificationFormat::verify_report`
  - `ExtensionCertificationFormat::export_to_json`
  - `ExtensionCertificationFormat::import_from_json`

## Verification artifacts

- `scripts/phase04-extension-certification-check.sh`
- generated artifacts:
  - `ci-artifacts/phase04-extension-certification/phase04-extension-certification-report.json`
  - `ci-artifacts/phase04-extension-certification/phase04-extension-certification-summary.md`
  - `ci-artifacts/phase04-extension-certification/phase04-extension-certification-tests.log`

## Verification

```bash
cargo test --test phase04_extension_certification_checklist --test phase04_extension_certification_checklist_runner --test phase04_extension_certification_checklist_doc -- --test-threads=1
bash scripts/phase04-extension-certification-check.sh
```

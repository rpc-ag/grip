# Phase 04 Incident Telemetry Bundles

Phase 04 standardizes incident telemetry bundles for postmortem reproducibility.

## Bundle contract

- format kind: `grip.incident.telemetry_bundle`
- schema version: `v1.0`
- reproducibility hash: `bundle_sha256`
- deterministic sections:
  - telemetry signals
  - incident timeline
  - artifact manifest

## Reproducibility policy

- Bundle generation must normalize ordering for telemetry, timeline, and artifacts.
- Artifact manifest entries must include path, size, and SHA-256 digest.
- Any payload mutation after generation must invalidate `bundle_sha256`.
- Postmortem reproducibility requires exporting the bundle JSON and markdown summary together.

## Implementation

- `src/domain/incident_telemetry_bundle.rs`
  - `IncidentTelemetryBundleFormat::build_bundle`
  - `IncidentTelemetryBundleFormat::verify_bundle`
  - `IncidentTelemetryBundleFormat::export_to_json`
  - `IncidentTelemetryBundleFormat::import_from_json`

## Runner

- `scripts/phase04-incident-telemetry-bundle-check.sh`
- Artifacts:
  - `ci-artifacts/phase04-incident-telemetry/phase04-incident-telemetry-bundle.json`
  - `ci-artifacts/phase04-incident-telemetry/phase04-incident-telemetry-summary.md`
  - `ci-artifacts/phase04-incident-telemetry/phase04-incident-telemetry-tests.log`

## Verification

```bash
cargo test --test phase04_incident_telemetry_bundle --test phase04_incident_telemetry_bundle_runner --test phase04_incident_telemetry_bundle_doc -- --test-threads=1
bash scripts/phase04-incident-telemetry-bundle-check.sh
```

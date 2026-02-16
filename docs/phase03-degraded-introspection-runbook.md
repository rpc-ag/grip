# Phase 03 Degraded Introspection Runbook

This runbook defines the on-call response for degraded introspection incidents in Phase 03.

## Trigger contract

- Decode/introspection failures are non-fatal to core transport and must enter degraded mode with classed telemetry.
- Runtime-fatal conditions are limited to process safety failures (`panic`, `abort`, `OOM`).
- Introspection isolation defaults:
  - CPU cap: `15%`
  - Memory cap: `256 MiB`
  - Concurrency cap: `4`

## Detection signals

- Alert: `phase03_degraded_mode_entry`
- Dashboard state panel: `phase03_degraded_mode_state`
- Error class counters:
  - `grip_decode_error_malformed_total`
  - `grip_decode_error_unsupported_version_total`
  - `grip_decode_error_limit_exceeded_total`
  - `grip_decode_error_internal_total`

## Immediate operator response

1. Confirm service continuity first (transport connect/send/recv paths still progressing).
2. Confirm degraded-mode entry and identify dominant decode error class from counters.
3. Capture incident context:
  - deployment/profile
  - first-seen timestamp
  - dominant error class and rate
4. Reduce introspection pressure if needed (disable introspection-heavy features) while preserving core transport/persistence behavior.
5. Escalate immediately if process safety signals appear (`panic`, `abort`, `OOM`) or if degraded mode does not recover.

## Containment verification commands

Run isolation and alert-path checks:

```bash
cargo test --test introspection_failure_isolation --test introspection_failure_isolation_doc -- --test-threads=1
PHASE03_ALERT_FIRE_DRILL_REPORT_PATH=ci-artifacts/phase03-degraded-introspection/phase03-alert-fire-drill-report.md \
  scripts/phase03-synthetic-alert-drill.sh
```

## On-call dry run

Execute:

```bash
bash scripts/phase03-degraded-introspection-oncall-dry-run.sh
```

Default artifacts:

- `ci-artifacts/phase03-degraded-introspection/phase03-alert-fire-drill.log`
- `ci-artifacts/phase03-degraded-introspection/phase03-alert-fire-drill-report.md`
- `ci-artifacts/phase03-degraded-introspection/phase03-degraded-introspection-oncall-dry-run-report.md`

## Staged on-call dry-run record

Dry-run date: `2026-02-16`

Command set used:

```bash
bash scripts/phase03-degraded-introspection-oncall-dry-run.sh
```

Result: pass

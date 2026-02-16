# Phase 04 SLO Gate Automation

Phase 04 adds release-pipeline SLO gate automation covering:

- latency
- error-rate
- saturation
- cost

## Runtime gate logic

- `src/domain/slo_gate_automation.rs`
- Gate dimensions:
  - `latency_p99_ms`
  - `error_rate_bps`
  - `saturation_bps`
  - `cost_cents_per_million`
- Default thresholds:
  - `latency_p99_max_ms = 200`
  - `error_rate_max_bps = 100`
  - `saturation_max_bps = 9000`
  - `cost_max_cents_per_million = 250`

## Runner script

- `scripts/phase04-slo-gate-check.sh`
- Inputs:
  - `PHASE04_SLO_SCALE`
  - `PHASE04_LATENCY_P99_MAX_MS`
  - `PHASE04_ERROR_RATE_MAX_BPS`
  - `PHASE04_SATURATION_MAX_BPS`
  - `PHASE04_COST_MAX_CENTS_PER_MILLION`
  - `PHASE04_SLO_REPORT_PATH`
- Output report:
  - default `ci-artifacts/phase04-slo/phase04-slo-gate-report.md`

## Release workflow automation

- `.github/workflows/phase04-slo-gate.yml`
- Workflow name: `phase04-slo-gate`
- Gate job:
  - runs `bash scripts/phase04-slo-gate-check.sh`
  - uploads failure traces as `phase04-slo-gate-failure-traces` (14 days retention)
- `release-candidate` requires `needs: release-gate`, so failures block progression.

## Synthetic blocking drill

Run a forced-failure drill to prove pipeline blocking:

```bash
bash scripts/phase04-slo-gate-block-drill.sh
```

The drill sets strict limits such as `PHASE04_LATENCY_P99_MAX_MS=10` and succeeds only if the
SLO gate fails.

## Verification

```bash
cargo test --test phase04_slo_gate_automation --test phase04_slo_gate_automation_doc --test phase04_slo_gate_runner --test phase04_slo_gate_workflow --test phase04_slo_gate_workflow_doc --test phase04_slo_gate_block_drill_runner -- --test-threads=1
bash scripts/phase04-slo-gate-block-drill.sh
```

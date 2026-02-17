# Phase 03 Introspection Resilience

Phase 03 resilience hardening adds three deterministic safety controls:

- internal event ring buffer with bounded memory and export on degraded/fatal transitions
- deterministic chaos mode with seed-driven delay/drop/reset/slow-storage injection
- runtime self-protection controller that transitions `healthy -> degraded -> fatal` from sustained pressure and process-safety signals

## Runtime model

- `src/domain/introspection_resilience.rs`
- core types:
  - `InternalEventRingBuffer`
  - `DeterministicChaosConfig`
  - `RuntimeSelfProtectionController`

## Default policy

- ring capacity: `256` events (bounded, oldest-drop)
- deterministic chaos defaults:
  - seed: `20260216`
  - probabilities: delay `15%`, drop `5%`, reset `3%`, slow-storage `7%`
  - max delay budgets: delay `250ms`, slow-storage `500ms`
- runtime self-protection thresholds:
  - queue saturation >= `95%` for `60s` enters degraded mode
  - memory utilization >= `85%` for `60s` enters degraded mode
  - fd utilization >= `90%` for `60s` enters degraded mode
  - process-safety failures escalate to fatal immediately
  - recovery requires all three resource utilizations <= `80%`

## Related guides

- `docs/phase03-deterministic-chaos-guide.md`
- `docs/phase03-runtime-self-protection-runbook.md`

## Runner script

- `scripts/phase03-introspection-resilience-check.sh`
- generated artifacts:
  - `ci-artifacts/phase03-introspection-resilience/phase03-introspection-resilience-tests.log`
  - `ci-artifacts/phase03-introspection-resilience/phase03-introspection-resilience-report.md`

## Verification

```bash
cargo test --test phase03_introspection_resilience --test phase03_introspection_resilience_runner --test phase03_introspection_resilience_doc -- --test-threads=1
bash scripts/phase03-introspection-resilience-check.sh
```

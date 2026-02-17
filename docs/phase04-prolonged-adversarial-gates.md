# Phase 04 Prolonged Adversarial and Failure-Injection Gates

This document defines the Phase 04 release-gate contract for prolonged adversarial campaigns,
performance thresholds, and security outcomes.

## Scope

- prolonged campaign duration gate
- failure-injection stability gate
- control-plane latency under adversarial load
- security/no-compromise gates:
  - unauthorized bypass count must remain `0`
  - sandbox escape count must remain `0`
  - runtime panic count must remain `0`

## Inputs

- `src/domain/prolonged_adversarial_gate.rs`
- `src/domain/chaos_suite.rs`
- `tests/phase04_chaos_suite.rs`

## Gate thresholds (defaults)

- minimum campaign duration: `6h`
- minimum failure-injection runs: `200`
- minimum failure-injection pass rate: `9900 bps`
- maximum control-plane p99 latency under adversarial campaign: `750 ms`

## Output artifact

- `ci-artifacts/phase04-adversarial-gates/phase04-prolonged-adversarial-gates-report.md`

## Implementation and verification

- evaluator:
  - `evaluate_prolonged_adversarial_gate`
- report renderer:
  - `render_prolonged_adversarial_gate_report_markdown`

```bash
cargo test --test phase04_prolonged_adversarial_gates --test phase04_prolonged_adversarial_gates_doc -- --test-threads=1
bash scripts/phase04-prolonged-adversarial-gates-check.sh
```

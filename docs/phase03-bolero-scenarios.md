# Phase 03 Bolero Scenario Corpus

Phase 03 adds `bolero` stateful/property suites with reproducible seed control and corpus reduction for minimized cases.

## Targets

- `phase03_bolero_scenarios`: protocol/decode metadata and classification invariants.
- `phase03_bolero_state_scenarios`: state-machine invariants for connection transitions.

## Seed corpus

- `tests/phase03_bolero_scenarios/corpus/seed-basic`
- `tests/phase03_bolero_state_scenarios/corpus/seed-basic`

## Reproducible + minimization runner

- Script: `scripts/phase03-bolero-scenarios.sh`
- Defaults:
  - `BOLERO_ENGINE=random`
  - `BOLERO_RUNS=256`
  - `BOLERO_SEED=20260214`
  - `TOOLCHAIN=nightly`
  - `ARTIFACT_ROOT=ci-artifacts/phase03-bolero`

The script runs each target with fixed seed and artifact output, then executes:

- `cargo bolero reduce <target> --engine random`

to reduce corpus inputs to minimized cases.

## Verification command

```bash
BOLERO_ENGINE=random BOLERO_RUNS=64 BOLERO_SEED=20260214 TOOLCHAIN=nightly \
  ARTIFACT_ROOT=ci-artifacts/phase03-bolero \
  scripts/phase03-bolero-scenarios.sh
```

# Phase 03 Property/Fuzz Jobs (CI + Nightly)

This workflow wires Phase 03 property and fuzz coverage into regular CI smoke checks and nightly extended runs.

## Workflow

- File: `.github/workflows/phase03-property-fuzz-jobs.yml`
- Workflow name: `phase03-property-fuzz-jobs`
- Triggers:
  - CI smoke: `pull_request`, `push` to `main`
  - Nightly extended: `schedule` (`29 3 * * *`)
  - Manual replay: `workflow_dispatch`

## CI smoke suite

- `PROPTEST_RNG_ALGORITHM=cc PROPTEST_RNG_SEED=20260214 PROPTEST_CASES=256 cargo test --test protocol_state_invariants_proptest -- --test-threads=1 --nocapture`
- `TOOLCHAIN=nightly FUZZ_TIME_SECONDS=1 ARTIFACT_ROOT=ci-artifacts/phase03-property-fuzz/ci-fuzz scripts/phase03-nightly-parser-fuzz.sh`
- `BOLERO_ENGINE=random BOLERO_RUNS=64 BOLERO_SEED=20260214 TOOLCHAIN=nightly ARTIFACT_ROOT=ci-artifacts/phase03-property-fuzz/ci-bolero scripts/phase03-bolero-scenarios.sh`

## Nightly extended suite

- `PROPTEST_RNG_ALGORITHM=cc PROPTEST_CASES=2048 cargo test --test protocol_state_invariants_proptest -- --test-threads=1 --nocapture`
- `TOOLCHAIN=nightly FUZZ_TIME_SECONDS=30 ARTIFACT_ROOT=ci-artifacts/phase03-property-fuzz/nightly-fuzz scripts/phase03-nightly-parser-fuzz.sh`
- `BOLERO_ENGINE=random BOLERO_RUNS=512 BOLERO_SEED=20260214 TOOLCHAIN=nightly ARTIFACT_ROOT=ci-artifacts/phase03-property-fuzz/nightly-bolero scripts/phase03-bolero-scenarios.sh`

## Failure artifacts

On failure, the workflow uploads `ci-artifacts/phase03-property-fuzz/` via `actions/upload-artifact@v4`.

- Artifact names:
  - `phase03-property-fuzz-failure-traces-ci`
  - `phase03-property-fuzz-failure-traces-nightly`
- Retention: `retention-days: 14`
- Captured logs include:
  - `ci-proptest-smoke.log`
  - `ci-parser-fuzz-smoke.log`
  - `ci-bolero-smoke.log`
  - `nightly-proptest-extended.log`
  - `nightly-parser-fuzz-extended.log`
  - `nightly-bolero-extended.log`

# Phase 02 Chaos Jobs (CI + Nightly)

This workflow wires deterministic transport chaos coverage into both regular CI and nightly runs.

## Workflow

- File: `.github/workflows/phase02-chaos-jobs.yml`
- Workflow name: `phase02-chaos-jobs`
- Triggers:
  - CI: `pull_request`, `push` to `main`
  - Nightly: `schedule` (`17 3 * * *`)
  - Manual replay: `workflow_dispatch` with optional `chaos_seed`

## Deterministic chaos seed contract

- Workflow input: `chaos_seed` (manual replay).
- Default seed: `20260216` when no explicit input is provided.
- Runtime env passed to tests: `PHASE02_CHAOS_SEED=<seed>`.
- Seed capture files:
  - `ci-artifacts/phase02-chaos/ci-chaos-seed.txt`
  - `ci-artifacts/phase02-chaos/nightly-chaos-seed.txt`
  - `ci-artifacts/phase02-chaos/chaos-seed.txt`

## Runner and covered tests

- `scripts/phase02-chaos-profile-check.sh`
  - runs `packet_loss_chaos`
  - runs `reconnect_storm_multi_client`
  - writes `phase02-chaos-profile-tests.log` and `phase02-chaos-profile-report.md`

These two tests provide the required loss and reconnect-churn coverage for Phase 02.

## Failure trace artifacts

On failure, the workflow uploads `ci-artifacts/phase02-chaos/` via `actions/upload-artifact@v4`.

- Artifact names:
  - `phase02-chaos-failure-traces-ci`
  - `phase02-chaos-failure-traces-nightly`
- Retention: `retention-days: 14`
- Trace logs include:
  - `ci-phase02-chaos-profile.log`
  - `nightly-phase02-chaos-profile.log`
  - `phase02-chaos-profile-tests.log`
  - `phase02-chaos-profile-report.md`

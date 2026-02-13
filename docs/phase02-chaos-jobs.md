# Phase 02 Chaos Jobs (CI + Nightly)

This workflow wires deterministic transport chaos coverage into both regular CI and nightly runs.

## Workflow

- File: `.github/workflows/phase02-chaos-jobs.yml`
- Workflow name: `phase02-chaos-jobs`
- Triggers:
  - CI: `pull_request`, `push` to `main`
  - Nightly: `schedule` (`17 3 * * *`)
  - Manual replay: `workflow_dispatch`

## Covered tests

- `cargo test --test packet_loss_chaos -- --nocapture`
- `cargo test --test reconnect_storm_multi_client -- --nocapture`

These two tests provide the required loss and reconnect-churn coverage for Phase 02.

## Failure trace artifacts

On failure, the workflow uploads `ci-artifacts/phase02-chaos/` via `actions/upload-artifact@v4`.

- Artifact names:
  - `phase02-chaos-failure-traces-ci`
  - `phase02-chaos-failure-traces-nightly`
- Retention: `retention-days: 14`
- Trace logs include:
  - `ci-packet_loss_chaos.log`
  - `ci-reconnect_storm_multi_client.log`
  - `nightly-packet_loss_chaos.log`
  - `nightly-reconnect_storm_multi_client.log`

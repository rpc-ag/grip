# Phase 04 Live Operator Status UX

Phase 04 maintains an interactive `ratatui` status surface for operator confidence during rollout and failover.

## Live dashboard contract

The live status dashboard (`grip status --live`) must include:

- `requests/sec sparkline`
- `last 5 requests`
- `tunnel p99 latency`
- `rollout/failover state`

The `rollout/failover state` section explicitly shows:

- queue saturation
- degraded mode and reason
- routing mode
- active region
- failover target

## Plain-mode continuity

`grip status` default remains machine-readable plain output and now includes:

- `queue_saturation_percent`
- `degraded_mode`
- `degraded_reason`
- `routing_mode`
- `active_region`
- `failover_target_region`

## Implementation

- `src/status/mod.rs`
  - `StatusSnapshot`
  - `render_live_with_size`
  - `render_plain`

## Verification artifacts

- `scripts/phase04-live-operator-status-ux-check.sh`
- generated artifacts:
  - `ci-artifacts/phase04-live-status/phase04-live-status-dashboard.txt`
  - `ci-artifacts/phase04-live-status/phase04-live-status-tests.log`

## Verification

```bash
cargo test --test phase04_live_operator_status_ux --test phase04_live_operator_status_ux_runner --test phase04_live_operator_status_ux_doc -- --test-threads=1
bash scripts/phase04-live-operator-status-ux-check.sh
```

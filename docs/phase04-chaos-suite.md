# Phase 04 Chaos Suite

Phase 04 requires resilience validation through a deterministic chaos suite covering:

- dependency outage
- region partition
- control-plane overload

## Runtime evaluation model

- `src/domain/chaos_suite.rs`
- Core types:
  - `ChaosSuiteThresholds`
  - `DependencyOutageObservation`
  - `RegionPartitionObservation`
  - `ControlPlaneOverloadObservation`
  - `ChaosSuiteEvaluation`

## Default thresholds

- dependency recovery:
  - max recovery time: `60s`
  - minimum recovered sessions: `9900` bps (99%)
- region partition:
  - max health propagation p99: `5s`
  - max stale-health age in routing set: `15s`
- control-plane overload:
  - max saturation above 90%: `30s`
  - reject-on-overflow must remain enabled
  - silent drops must remain `0`

## Runner script

- `scripts/phase04-chaos-suite-check.sh`
- Inputs:
  - `PHASE04_CHAOS_SCALE`
  - `PHASE04_DEPENDENCY_RECOVERY_MAX_SECS`
  - `PHASE04_DEPENDENCY_RECOVERY_MIN_BPS`
  - `PHASE04_REGION_PROPAGATION_P99_MAX_SECS`
  - `PHASE04_REGION_STALE_HEALTH_MAX_SECS`
  - `PHASE04_CONTROL_PLANE_SATURATION_MAX_SECS`
  - `PHASE04_DEPENDENCY_RECOVERED_SESSIONS_BPS`
  - `PHASE04_DEPENDENCY_RECOVERY_OBSERVED_SECS`
  - `PHASE04_REGION_PROPAGATION_P99_OBSERVED_SECS`
  - `PHASE04_REGION_STALE_HEALTH_OBSERVED_SECS`
  - `PHASE04_CONTROL_PLANE_SATURATION_OBSERVED_SECS`
  - `PHASE04_CONTROL_PLANE_REJECT_ON_OVERFLOW`
  - `PHASE04_CONTROL_PLANE_SILENT_DROP_COUNT`
- Artifacts:
  - `ci-artifacts/phase04-chaos/phase04-chaos-suite-tests.log`
  - `ci-artifacts/phase04-chaos/phase04-chaos-suite-report.md`

## Verification

```bash
cargo test --test phase04_chaos_suite --test phase04_chaos_suite_runner --test phase04_chaos_suite_doc -- --test-threads=1
bash scripts/phase04-chaos-suite-check.sh
```

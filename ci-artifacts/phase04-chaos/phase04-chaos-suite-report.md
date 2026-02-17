# Phase 04 Chaos Suite Report

| Scenario | Status |
| --- | --- |
| `dependency_outage` | pass |
| `region_partition` | pass |
| `control_plane_overload` | pass |

## Observations

- dependency outage: recovered_sessions_bps=`9950`, recovery_time_secs=`40`
- region partition: propagation_p99_secs=`4`, max_stale_health_age_secs=`10`
- control-plane overload: saturation_above_90_secs=`20`, reject_on_overflow=`true`, silent_drop_count=`0`

## Thresholds

- dependency recovery max: `60`s
- dependency recovery min: `9900` bps
- region propagation p99 max: `5`s
- region stale-health max: `15`s
- control-plane saturation above 90% max: `30`s

## Decision

- overall result: **pass**

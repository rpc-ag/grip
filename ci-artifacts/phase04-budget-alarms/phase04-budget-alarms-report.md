# Phase 04 Budget Alarm Governance Report

| Gate Class | Breached | Mode | Decision | Exception | Deploy Allowed |
| --- | --- | --- | --- | --- | --- |
| `latency` | yes | warn-only | `warn_only_calibration` | `-` | yes |
| `error_rate` | yes | hard-block | `hard_block_bypassed_with_exception` | `phase04-budget-exc-001` | yes |
| `saturation` | no | hard-block | `within_budget` | `-` | yes |
| `cost` | yes | warn-only | `warn_only_missing_baseline` | `-` | yes |

## Governance Thresholds

- warn-only calibration window: `14` days
- exception ttl max: `7` days
- max active exceptions per class: `2`

## Decision

- overall result: **pass**
- evaluation timestamp: `1800000000s` since unix epoch

# Phase 03 Internal Event Ring Buffer Export

- trigger state: `degraded`
- dropped events: `1`
- exported events: `8`

| unix_secs | component | event_code | severity | state | message |
| ---: | --- | --- | --- | --- | --- |
| 1800000001 | `introspection.worker` | `prelude_1` | `info` | `healthy` | prelude event 1 |
| 1800000002 | `introspection.worker` | `prelude_2` | `info` | `healthy` | prelude event 2 |
| 1800000003 | `introspection.worker` | `prelude_3` | `info` | `healthy` | prelude event 3 |
| 1800000004 | `introspection.worker` | `prelude_4` | `info` | `healthy` | prelude event 4 |
| 1800000005 | `introspection.worker` | `prelude_5` | `info` | `healthy` | prelude event 5 |
| 1800000006 | `introspection.worker` | `prelude_6` | `info` | `healthy` | prelude event 6 |
| 1800000007 | `introspection.worker` | `prelude_7` | `info` | `healthy` | prelude event 7 |
| 1800000100 | `runtime.self_protection` | `enter_degraded` | `warning` | `degraded` | self-protection action `enter_degraded`: queue saturation 97% sustained 65s exceeds threshold 95% for 60s |


# Phase 03 Deterministic Chaos Timeline

- seed: `20260216`
- probabilities: delay=`20%`, drop=`8%`, reset=`5%`, slow_storage=`10%`
- max delay: `250ms`
- max slow-storage delay: `500ms`

| step | decision |
| ---: | --- |
| 0 | `none` |
| 1 | `none` |
| 2 | `none` |
| 3 | `reset_connection` |
| 4 | `drop` |
| 5 | `none` |
| 6 | `none` |
| 7 | `none` |
| 8 | `delay(76ms)` |
| 9 | `none` |
| 10 | `none` |
| 11 | `none` |
| 12 | `delay(8ms)` |
| 13 | `none` |
| 14 | `none` |
| 15 | `delay(111ms)` |


# Phase 03 Runtime Self-Protection Evaluation

- previous state: `healthy`
- next state: `degraded`
- action: `enter_degraded`
- reasons:
  - queue saturation 97% sustained 65s exceeds threshold 95% for 60s


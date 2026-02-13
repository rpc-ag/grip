# Persistence Queue and Backpressure Matrix (Phase 02)

This document defines the Phase 02 persistence queue capacity contract and overload/backpressure behavior.

## Queue capacity table

| Boundary | Capacity contract | Source |
| --- | --- | --- |
| Persistence write queue | `DEFAULT_WRITE_QUEUE_CAPACITY = 1024` | `src/persistence/mod.rs` |
| Replay request max items | `DEFAULT_REPLAY_MAX_ITEMS = 256` (max `1024`) | `src/persistence/mod.rs` |
| Replay window capacity | `DEFAULT_REPLAY_WINDOW_CAPACITY = 32` (max `128`) | `src/persistence/mod.rs` |
| Replay chunk timeout | `DEFAULT_REPLAY_CHUNK_TIMEOUT = 50ms` | `src/persistence/mod.rs` |

## Backpressure and overload policy matrix

| Boundary | Trigger | Runtime behavior | Error/status mapping | Operator action |
| --- | --- | --- | --- | --- |
| Persistence write queue | queue full (`try_send` returns `Full`) | reject-on-overflow, no silent drop | `PersistenceError::QueueOverflow { capacity }` -> `PERSISTENCE_QUEUE_OVERFLOW` / `429` | reduce producer rate or increase queue capacity |
| Replay stream window | downstream stalls until `chunk_send_timeout` | stop replay stream as timed out | `ReplayMetrics::overload_mapping()` -> `REPLAY_BACKPRESSURE_TIMEOUT` / `503` | retry with smaller replay window or lower downstream rate |
| Persistence queue utilization (policy threshold) | soft backpressure at `>80%` for `10s` | admission pressure and operator warning | policy threshold | monitor and shed optional load |
| Persistence queue utilization (policy threshold) | overload reject-on-overflow at `>95%` immediate or `>90%` for `30s` | reject new persistence work deterministically | policy threshold | immediate mitigation or rollback gating action |

## Verification references

- Queue overflow behavior:
  - `persistence_write_actor_reports_deterministic_queue_overflow`
  - `persistence_queue_overflow_maps_to_explicit_status_and_code`
- Replay timeout backpressure mapping:
  - `replay_backpressure_timeout_maps_to_explicit_status_and_code`

Suggested command:

```bash
cargo test --test persistence_write_actor --test overload_response_mapping -- --test-threads=1
```

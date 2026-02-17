# Phase 02 Persistence/Replay/Overload Core Closure

This closure completes the Phase 02 persistence boundary batch:

- `96` persistence actor integration with write/read APIs and bounded queue contracts
- `97` replay chunk streaming with windowed, backpressure-aware async delivery
- `98` explicit overload response mapping by boundary (ingress/persistence/replay)

## Implementation contract

- Persistence actor:
  - bounded command queue (`PersistenceWriteHandle::start(queue_capacity, policy)`)
  - deterministic queue overflow (`PersistenceError::QueueOverflow { capacity }`)
  - write/read APIs (`commit`, `committed_records`, `recovery_snapshot`)
  - normalized commit policy bounds (`max_batch_items >= 1`, `max_batch_delay >= 1ms`)
- Replay streaming:
  - bounded windowed delivery (`start_replay_stream(ReplayRequest)`)
  - request normalization:
    - `start_commit_index >= 1`
    - `max_items` clamped to `[1, 1024]`
    - `window_capacity` clamped to `[1, 128]`
    - `chunk_send_timeout >= 1ms`
  - cancellation and timeout paths surfaced through `ReplayMetrics`
- Overload mapping:
  - ingress overload: `503` / `INGRESS_OVERLOAD`
  - persistence queue overflow: `429` / `PERSISTENCE_QUEUE_OVERFLOW`
  - replay timeout backpressure: `503` / `REPLAY_BACKPRESSURE_TIMEOUT`
  - non-overload paths do not emit overload mappings

## Verification suite

- `persistence_write_actor`
- `replay_chunk_streaming`
- `overload_response_mapping`
- `persistence_queue_backpressure_table_doc`
- `phase02_persistence_replay_overload_core_doc`
- `phase02_persistence_replay_overload_core_runner`

## Runner

- `scripts/phase02-persistence-replay-overload-core-check.sh`

```bash
bash scripts/phase02-persistence-replay-overload-core-check.sh
```

# Replay Memory Bounds Tests (Phase 02)

This test validates replay memory behavior under a large-stream scenario and checks RSS against a bounded budget.

## Scenario

- Seed more than `MAX_REPLAY_MAX_ITEMS` records with large payloads.
- Start replay with unbounded request inputs so normalization clamps to:
  - `max_items = MAX_REPLAY_MAX_ITEMS`
  - `window_capacity = MAX_REPLAY_WINDOW_CAPACITY`
- Sample process RSS during replay and compute replay peak delta from pre-replay baseline.

## Budget check

- Replay RSS delta is compared against a deterministic budget:
  - `3x` replay payload budget for clamped max items
  - plus fixed `16 MiB` headroom
- Test fails if replay peak RSS exceeds that budget.

## Test

- `replay_large_stream_rss_stays_within_budget`

Suggested command:

```bash
cargo test --test replay_memory_bounds -- --test-threads=1
```

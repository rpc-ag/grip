# Replay Cap Defaults and Operational Impact (Phase 02)

Phase 02 replay delivery is bounded by explicit defaults and hard caps to prevent unbounded
buffering and to preserve stable backpressure behavior.

## Defaults and hard caps

Defined in `src/persistence/mod.rs`:

- `DEFAULT_REPLAY_MAX_ITEMS = 256`
- `MAX_REPLAY_MAX_ITEMS = 1024`
- `DEFAULT_REPLAY_WINDOW_CAPACITY = 32`
- `MAX_REPLAY_WINDOW_CAPACITY = 128`
- `DEFAULT_REPLAY_CHUNK_TIMEOUT = 50ms`

`ReplayRequest` normalization clamps runtime values:

- `start_commit_index >= 1`
- `max_items` clamped to `[1, 1024]`
- `window_capacity` clamped to `[1, 128]`
- `chunk_send_timeout >= 1ms`

## Operational impact

- Lower `max_items`:
  - reduced replay burst size and memory pressure
  - more client round-trips for large history recovery
- Higher `max_items` (up to hard cap):
  - fewer round-trips for catch-up
  - higher per-request payload pressure
- Lower `window_capacity`:
  - tighter memory bound and stronger downstream pacing
  - increased producer blocking under slow consumers
- Higher `window_capacity` (up to hard cap):
  - smoother throughput for healthy consumers
  - larger bounded in-flight replay window
- Lower `chunk_send_timeout`:
  - faster fail/abort behavior under stalled clients
  - more timeout-induced replay interruptions
- Higher `chunk_send_timeout`:
  - better tolerance for transient client stalls
  - slower detection of persistent replay backpressure

## CTO guidance (safe default)

- Keep defaults for general OSS profile unless replay-specific SLO data indicates otherwise.
- Tune one parameter at a time and validate with replay memory-bound tests before rollout.
- Never bypass hard caps; treat cap increases as release-gated changes.

## Verification references

- `replay_stream_enforces_bounded_memory_limits_per_request`
- `replay_large_stream_rss_stays_within_budget`
- `replay_backpressure_timeout_maps_to_explicit_status_and_code`
- `replay_cap_enforces_hard_max_length_and_start_index_normalization`
- `replay_cap_honors_client_window_backpressure_timeout`

Suggested command:

```bash
cargo test --test replay_chunk_streaming --test replay_memory_bounds --test overload_response_mapping --test phase02_replay_cap_enforcement -- --test-threads=1
```

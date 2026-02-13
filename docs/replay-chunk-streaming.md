# Replay Chunk Streaming (Phase 02)

The persistence replay API is streaming-first and bounded by request-level limits.

## API Contract

- Entry point: `PersistenceWriteHandle::start_replay_stream(ReplayRequest)`
- Replay stream yields ordered `ReplayChunk` values (`commit_index`, `stream_id`, `payload`).
- `ReplayRequest` is normalized before execution:
  - `start_commit_index` minimum is `1`
  - `max_items` is clamped to `[1, 1024]`
  - `window_capacity` is clamped to `[1, 128]`
  - `chunk_send_timeout` minimum is `1ms`

## Bounded + Cancellable Behavior

- Replay delivery uses a bounded channel (`window_capacity`) to avoid unbounded buffering.
- Operators/callers can cancel an active stream with `ReplayStream::cancel()`.
- If the consumer disappears, replay delivery stops and reports `cancelled=true`.
- Per-chunk delivery timeout is enforced by `chunk_send_timeout` and reports `timed_out=true` if exceeded.

## Metrics

Each replay stream emits `ReplayMetrics`:

- `start_to_first_byte`: elapsed duration from stream start to first delivered chunk
- `emitted_chunks`: number of chunks successfully delivered
- `cancelled`: whether delivery ended due to stream cancellation/receiver closure
- `timed_out`: whether delivery ended due to per-chunk timeout


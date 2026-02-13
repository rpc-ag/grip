# Spawn Instrumentation Wrapper (MVP)

All runtime task spawning uses a shared wrapper:

- API: `runtime::task::spawn_task(task_name, future)`
- Required span fields:
  - `task_name`
  - `parent_id`

## Parent ID contract

- `parent_id` is always emitted.
- When no parent span exists, `parent_id="root"` is emitted.
- When a parent span exists, `parent_id` is derived from the current parent span id.

## Policy

- Direct `tokio::spawn` use is reserved for the wrapper implementation.
- Runtime callsites use `spawn_task` so span metadata is consistent.

## Phase 02 enforcement

- Persistence workers are spawned through the same helper:
  - `persistence_write_actor`
  - `persistence_replay_stream`
- Transport and persistence modules must not call `tokio::spawn` directly.
- Trace tests assert both `task_name` and `parent_id` for captured `runtime_task` spans.

Suggested command:

```bash
cargo test --test spawn_instrumentation -- --test-threads=1
```

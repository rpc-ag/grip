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
- Phase-owned callsites use `spawn_task` so span metadata is consistent.

## Phase 03 enforcement

- Persistence workers are spawned through the same helper:
  - `persistence_write_actor`
  - `persistence_replay_stream`
- Service and runtime tasks are spawned through the same helper:
  - `edge_http_server`
- Direct `tokio::spawn` in `src/` is disallowed outside `src/runtime/task.rs`.
- `runtime_task` span creation is centralized in `src/runtime/task.rs`.
- Trace assertions intentionally fail when required metadata is missing:
  - `tracing_validator_rejects_runtime_task_missing_parent_id`
  - `tracing_validator_rejects_runtime_task_missing_task_name`

Suggested command:

```bash
cargo test --test spawn_instrumentation -- --test-threads=1
```

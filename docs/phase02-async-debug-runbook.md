# Phase 02 Async-Debug Runbook (`tokio-console`)

This runbook is for Phase 02 transport/persistence reliability work. It uses a dedicated smoke binary that enables `console-subscriber` and drives deterministic transport + persistence activity.

## Preconditions

- Rust toolchain installed.
- `tokio-console` installed:

```bash
cargo install tokio-console
```

- Tokio unstable cfg enabled for the process:

```bash
export RUSTFLAGS="--cfg tokio_unstable"
```

## Start the Phase 02 async-debug smoke process

Recommended (debug profile):

```bash
GRIP_PROFILE=debug cargo run --bin phase02-async-debug-smoke
```

Optional (chaos profile + explicit opt-in):

```bash
GRIP_PROFILE=chaos GRIP_ENABLE_TOKIO_CONSOLE=1 cargo run --bin phase02-async-debug-smoke
```

Optional runtime duration override (default `20`, max `60`):

```bash
GRIP_PHASE02_ASYNC_DEBUG_SECONDS=30 GRIP_PROFILE=debug cargo run --bin phase02-async-debug-smoke
```

## Attach `tokio-console`

In a second terminal:

```bash
tokio-console
```

## What to inspect

- Runtime task spans with required fields: `task_name`, `parent_id`.
- Persistence worker activity: `persistence_write_actor`.
- Replay worker activity: `persistence_replay_stream`.
- Startup message confirms console mode:
  - `tokio-console runtime diagnostics enabled`

## Verification checklist

- Startup logs show console enablement in debug profile or explicit env opt-in mode.
- `tokio-console` attaches successfully during the smoke run.
- Task list updates while persistence commits/replay are active.
- If both debug profile and env opt-in are disabled, startup logs report console disabled.

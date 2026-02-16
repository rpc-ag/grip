# Phase 03 Async-Debug Runbook (`tokio-console`)

This runbook documents the local Phase 03 async-debug workflow for tracing/metrics/runtime inspection with `tokio-console`.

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

## Start `grip-edge` with runtime console enabled

Recommended (debug profile):

```bash
GRIP_PROFILE=debug GRIP_EDGE_LISTEN_ADDR=127.0.0.1:0 cargo run --bin grip-edge
```

Optional (non-debug profile + explicit opt-in):

```bash
GRIP_PROFILE=production GRIP_ENABLE_TOKIO_CONSOLE=1 GRIP_EDGE_LISTEN_ADDR=127.0.0.1:0 cargo run --bin grip-edge
```

## Attach `tokio-console`

In a second terminal:

```bash
tokio-console
```

## What to inspect

- Runtime task spans with required fields: `task_name`, `parent_id`.
- Core runtime task activity, including `edge_http_server`.
- Startup console enablement message:
  - `tokio-console runtime diagnostics enabled`

## Engineer onboarding dry run

Run the automated dry-run script:

```bash
bash scripts/phase03-async-debug-onboarding-dry-run.sh
```

Default artifacts:

- `ci-artifacts/phase03-async-debug-onboarding/grip-edge-startup.log`
- `ci-artifacts/phase03-async-debug-onboarding/phase03-async-debug-onboarding-report.md`

## Verification checklist

- Startup logs include `tokio-console runtime diagnostics enabled`.
- `tokio-console` can attach and show runtime tasks.
- Disabling both `GRIP_PROFILE=debug` and `GRIP_ENABLE_TOKIO_CONSOLE` removes console enablement.

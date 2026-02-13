# Async Debug Profile Runbook (`tokio-console`)

This runbook explains how to inspect the Phase 01 actor runtime with `tokio-console`.

## Preconditions

- Rust toolchain installed.
- `tokio-console` installed:

```bash
cargo install tokio-console
```

- Tokio unstable instrumentation enabled for the process:

```bash
export RUSTFLAGS="--cfg tokio_unstable"
```

## Enable runtime console

Use either profile-driven enablement (`debug`) or explicit env opt-in.

### Option A: Debug profile (recommended)

```bash
GRIP_PROFILE=debug cargo run --bin grip-edge
```

### Option B: Explicit opt-in env (non-debug profile)

```bash
GRIP_ENABLE_TOKIO_CONSOLE=1 cargo run --bin grip-edge
```

## Attach `tokio-console`

In a second terminal:

```bash
tokio-console
```

You should see runtime tasks, including Phase 01 runtime task spans such as `edge_http_server`.

## Verification checklist

- `grip-edge` startup logs include `tokio-console runtime diagnostics enabled`.
- `tokio-console` shows task activity and updates while requests hit the server.
- Disabling both `GRIP_PROFILE=debug` and `GRIP_ENABLE_TOKIO_CONSOLE` removes the console enablement log.

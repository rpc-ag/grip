# Feature Profiles and Runtime Behavior (MVP)

This document defines the MVP runtime profiles and their intended behavior.

## Profile resolution

Profile selection is resolved in fixed precedence order:

1. CLI flag: `--profile <PROFILE>`
2. Environment variable: `GRIP_PROFILE`
3. Config file value: `grip.toml` (`profile = "..."`) or explicit `GRIP_CONFIG_PATH`
4. Fallback default: `production`

Accepted profile names are:

- `production`
- `debug`
- `chaos`
- `introspection`

Unknown profile names are rejected at startup with an actionable diagnostic.

## Runtime behavior by profile

| Profile | Default/opt-in | Intended runtime behavior |
|---|---|---|
| `production` | Default | Safe baseline for normal runs. Non-interactive `grip status` output remains default; live dashboard is explicit via `--live`. |
| `debug` | Opt-in | Developer-focused mode for local diagnosis and richer troubleshooting workflows. Runtime console/extra debug instrumentation are enabled only in explicit debug or explicit opt-in workflows (`GRIP_ENABLE_TOKIO_CONSOLE=1`). |
| `chaos` | Opt-in | Controlled fault-injection profile used only for resilience testing. Must be explicitly selected and never activated implicitly. |
| `introspection` | Opt-in | Extra introspection/inspection surfaces for deep analysis. Intended to run with strict bounds so core transport remains non-blocking. |

## MVP implementation status

Phase 00 guarantees profile parsing/validation and strict precedence enforcement.

Per-profile advanced runtime controls are staged incrementally in later phases, but the profile contract and operator expectations above are already fixed and documented for consistent behavior.

Async runtime debug workflow: `docs/async-debug-profile-runbook.md`.

Phase 02 transport/persistence async-debug workflow: `docs/phase02-async-debug-runbook.md`.

## Quick examples

```bash
# default production profile
cargo run --bin grip -- status

# explicit debug profile via CLI flag
cargo run --bin grip -- --profile debug status

# explicit profile via environment
GRIP_PROFILE=chaos cargo run --bin grip -- status

# config-file-driven profile
printf 'profile = "introspection"\n' > grip.toml
cargo run --bin grip -- status
```

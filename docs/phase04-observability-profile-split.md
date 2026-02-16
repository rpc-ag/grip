# Phase 04 Observability Profile Split

Phase 04 keeps the environment-aware observability split stable during rollout and failover.

## Policy

- `production` profile uses JSON logs (`fmt_json`).
- local profiles (`debug`, `chaos`, `introspection`) use pretty logs (`fmt_pretty`).
- runtime console tooling (`console_subscriber`) stays disabled by default outside `debug`.
- `debug` enables `console_subscriber` automatically.
- non-debug profiles can opt in with `GRIP_ENABLE_TOKIO_CONSOLE=1`.

## Runtime contract

- `src/runtime/observability.rs`
  - `observability_profile_split_matrix`
  - `render_observability_profile_split_markdown`
- `src/runtime/async_debug.rs`
  - `TOKIO_CONSOLE_OPT_IN_ENV_VAR`
  - `resolve_async_debug_console_config`

## Verification artifacts

- `scripts/phase04-observability-profile-split-check.sh`
- generated report:
  - `ci-artifacts/phase04-observability/phase04-observability-profile-split.md`
  - `ci-artifacts/phase04-observability/phase04-observability-profile-split-tests.log`

## Verification

```bash
cargo test --test phase04_observability_profile_split --test phase04_observability_profile_split_runner --test phase04_observability_profile_split_doc -- --test-threads=1
bash scripts/phase04-observability-profile-split-check.sh
```

# Tracing Subscriber Profile Stack (Phase 03)

Phase 03 wires an environment-aware `tracing-subscriber` stack with explicit profile behavior.

## Profile behavior

- `production` profile:
  - format: JSON
  - layers: `env_filter`, `fmt_json`
- local profiles (`debug`, `chaos`, `introspection`):
  - format: pretty
  - layers: `env_filter`, `fmt_pretty`

## `tokio-console` layer policy

- `debug` profile enables `console_subscriber` automatically.
- Any non-debug profile can opt in with `GRIP_ENABLE_TOKIO_CONSOLE=1`.
- Without debug profile or explicit opt-in, `console_subscriber` is disabled.
- When enabled, the runtime exposes the console endpoint at `127.0.0.1:6669` by default.

## Integration verification

- `production_profile_uses_json_layers_without_console_by_default`
- `local_profiles_use_pretty_format_without_console_by_default`
- `debug_profile_enables_console_layer_with_pretty_format`
- `explicit_console_opt_in_enables_console_layer_for_non_debug_profiles`
- `production_profile_formats_logs_as_json_output`
- `local_profile_formats_logs_as_pretty_output`
- `debug_profile_exposes_default_console_endpoint`

Suggested command:

```bash
cargo test --test tracing_subscriber_profiles -- --test-threads=1
```

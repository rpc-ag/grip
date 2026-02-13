# Reconnect Storm Smoke Test (MVP)

This smoke test validates the fixed Phase 00 reconnect contract under repeated connection failures.

## Contract assertions

- Base reconnect backoff is `250ms`.
- Backoff is bounded with a maximum of `30s`.
- After `12` consecutive reconnect failures, state transitions to terminal `NeedsAttention`.
- Reconnect status carries:
  - retry attempt
  - next retry delay
  - last failure reason

## Verification command

```bash
cargo test --test reconnect_storm_smoke
```

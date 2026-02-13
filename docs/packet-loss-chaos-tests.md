# Packet-Loss Chaos Test Profiles (Phase 02)

This test profile validates transport stability and reconnect behavior under deterministic loss injection.

## Deterministic scenarios

- `1%` loss: drop every 100th frame.
- `5%` loss: drop every 20th frame.
- `burst` loss: drop two fixed windows (`40..50` and `90..100` frame indices).

## Verification expectations

- No panic during chaos run.
- QUIC and WS both reconnect successfully after each injected loss event.
- All frames are eventually delivered after reconnect.
- Reconnect count equals deterministic drop count for each scenario.

## Test coverage

- `packet_loss_chaos_profiles_keep_adapters_stable_and_reconnectable`

Suggested command:

```bash
cargo test --test packet_loss_chaos -- --test-threads=1
```

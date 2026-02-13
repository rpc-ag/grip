# Reconnect Storm Multi-Client Harness (Phase 02)

This test harness validates reconnect behavior under a deterministic multi-client storm.

## Scenario

- Clients: `48` total (`24` QUIC + `24` WebSocket).
- Outage window: fixed outage period where reconnect attempts fail.
- Recovery window: reconnect attempts succeed.
- Retry budget: max `12` reconnect attempts per simulation tick.

## Verification gates

- Retry rate stays bounded (`attempts_per_tick <= 12`).
- Queue depth remains stable and bounded by client count.
- Queue drains by end of recovery window.
- All clients reconnect successfully and resume frame send/recv.
- No panic during storm simulation.

## Test

- `reconnect_storm_multi_client_harness_bounds_retry_rate_and_queue_depth`

Suggested command:

```bash
cargo test --test reconnect_storm_multi_client -- --test-threads=1
```

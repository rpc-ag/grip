# Buffer Reuse Soak Tests (Phase 02)

This soak profile validates fixed-page transport buffer reuse under long-run churn.

## Scenario

- Simulated 30-minute churn timeline (`1800s`) at fixed frame rate.
- Run independently for QUIC and WebSocket adapters.
- Replay-size payloads remain below pool page size to exercise lease reuse.

## Verification gates

- Pool hit ratio must remain `>= 95%`.
- RSS drift from start-of-soak to end-of-soak must remain `<= 5%`.
- Peak RSS drift is recorded in assertion output for diagnostics but does not gate pass/fail.
- Test fails fast if either adapter violates thresholds.

## Test

- `buffer_reuse_soak_meets_hit_ratio_and_rss_drift_thresholds`

Suggested command:

```bash
cargo test --test buffer_reuse_soak -- --test-threads=1
```

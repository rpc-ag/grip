# Bounded-Memory Soak Profile

Phase 01 includes a deterministic soak harness at `runtime::soak` for bounded queue + memory checks.

Profiles:
- `SoakProfile::ci_short()`:
  - `duration = 30s`
  - `sample_interval = 1s`
  - same pass thresholds as long soak
- `SoakProfile::thirty_minute()`:
  - `duration = 30m`
  - queue depth p95 must stay `<= 80%` of configured queue capacity
  - RSS drift proxy must stay `<= 5%`

Run command:

```bash
cargo test --test bounded_memory_soak -- --test-threads=1
```

The harness reports pass/fail through test assertions and is intended for CI-safe gating before longer nightly chaos/load suites.

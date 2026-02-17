# Phase 02 Seeded Transport + Persistence Chaos Tests

This suite adds deterministic fault-injection coverage for transport and persistence paths using
seeded chaos timelines.

## Scope

- Transport adapter paths (`quic`, `ws`) stay reconnectable under deterministic faults.
- Persistence commit/replay path remains consistent during the same scenarios.
- Fault scenarios are explicitly covered:
  - `delay`
  - `drop`
  - `reset_connection`
  - `slow_storage`

## Seed contract

- Runtime seed env: `PHASE02_CHAOS_SEED`.
- Default seed: `20260216`.
- Deterministic timeline generated via `DeterministicChaosConfig` +
  `generate_deterministic_chaos_timeline`.

## Verification tests

- `seeded_transport_persistence_chaos_profiles_cover_delay_drop_reset_and_slow_storage`
- `replay_cap_enforces_hard_max_length_and_start_index_normalization`
- `replay_cap_honors_client_window_backpressure_timeout`
- `data_plane_version_migration_matrix_accepts_only_current_schema`
- `unsupported_schema_rejection_is_deterministic_across_retries`

Suggested commands:

```bash
PHASE02_CHAOS_SEED=20260216 cargo test --test phase02_seeded_transport_persistence_chaos -- --test-threads=1
cargo test --test phase02_replay_cap_enforcement --test phase02_data_plane_version_migration -- --test-threads=1
```

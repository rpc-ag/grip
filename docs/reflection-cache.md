# Reflection Cache (Phase 03)

Phase 03 introduces a bounded reflection cache with deterministic TTL expiry and deterministic capacity eviction order.

## Module

- `src/introspection/cache.rs`
- Type: `ReflectionCache<K, V>`

## Contract

- Cache is bounded by explicit `capacity`.
- Entries have explicit `ttl`.
- Eviction policy at capacity is deterministic FIFO based on insertion/refresh order.
- Expiry is deterministic at TTL cutoff (`expires_at <= now`).

## Deterministic verification coverage

- `reflection_cache_evicts_in_deterministic_fifo_order_at_capacity`
- `reflection_cache_expires_entries_deterministically_by_ttl_cutoff`
- `reflection_cache_produces_identical_snapshots_for_repeated_sequences`

Suggested command:

```bash
cargo test --test reflection_cache -- --test-threads=1
```

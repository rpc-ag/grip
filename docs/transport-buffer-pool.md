# Transport Buffer Pool (Phase 02)

This document records the fixed-page buffer lease integration for transport hot loops in Phase 02.

## Scope

- Applies to both `QuicTransportAdapter` and `WsTransportAdapter`.
- Uses `sharded-slab` as the fixed-page backing store.
- Keeps adapter semantics unchanged (`TransportEvent::Frame` still surfaces owned payload bytes).

## Lease Model

- `TransportBufferPool::queue_frame` runs on adapter `send` paths.
- Frames are encoded as:
  - `QueuedTransportFrame::Leased { stream_id, lease_key }` when a page lease is available.
  - `QueuedTransportFrame::Owned(TransportFrame)` when pooling is disabled, payload is oversized, or no page is available.
- `TransportBufferPool::materialize_frame` runs on adapter `recv` paths and returns an owned `TransportFrame`.

## Configuration

Pool settings use `TransportBufferPoolConfig`:

- `enabled`
- `page_size`
- `page_count`

`TransportBufferPoolConfig::disabled()` is used for baseline tests and safe rollback.

Constructor wiring now uses Phase 02 transport profile settings for pool sizing:

- `dev`: `4 KiB` pages, `1024` page count
- `default`: `4 KiB` pages, `8192` page count
- `high-throughput`: `8 KiB` pages, `32768` page count

Transport profile resolution and config examples are documented in `docs/transport-profile-config.md`.

## Verification Contract

Acceptance gate for this ticket:

- fresh allocations per frame p99 is no worse than `+10%` versus disabled-pool baseline.

Integration tests:

- `quic_buffer_pool_p99_fresh_allocations_stays_within_plus_10_percent_baseline`
- `ws_buffer_pool_p99_fresh_allocations_stays_within_plus_10_percent_baseline`

Suggested command:

```bash
cargo test --test quic_adapter_integration --test ws_adapter_integration -- --test-threads=1
```

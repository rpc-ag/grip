# Phase 02 Expanded Transport + Persistence Acceptance

This document defines the focused acceptance bundle for Phase 02 expanded transport/persistence readiness.

## Covered acceptance criteria

- Handshake/read-write/close semantics are consistent across QUIC and WS adapters.
- Persistence actor enforces explicit queue capacity with deterministic overflow behavior.
- Replay path is chunked/windowed and supports explicit cancellation + timeout behavior.
- Transport hot loops use pooled buffer leases instead of per-iteration fresh allocations.

## Verification tests

- Adapter semantic parity:
  - `quic_handshake_connects_and_emits_connected_event`
  - `quic_stream_lifecycle_supports_send_recv_and_close`
  - `ws_handshake_connects_and_emits_connected_event`
  - `ws_stream_lifecycle_supports_send_recv_and_close`
  - `conformance_suite_produces_identical_canonical_traces_for_quic_and_ws`
  - `adapters_expose_consistent_error_for_recv_without_events`
- Persistence queue contract:
  - `persistence_write_actor_reports_deterministic_queue_overflow`
  - `persistence_write_actor_rejects_zero_queue_capacity`
- Replay chunk/window/cancellation/timeout:
  - `replay_stream_reports_first_byte_metric_and_chunk_order`
  - `replay_stream_enforces_bounded_memory_limits_per_request`
  - `replay_stream_cancellation_stops_further_chunk_delivery`
- Pooled transport buffers:
  - `quic_buffer_pool_p99_fresh_allocations_stays_within_plus_10_percent_baseline`
  - `ws_buffer_pool_p99_fresh_allocations_stays_within_plus_10_percent_baseline`
  - `buffer_reuse_soak_meets_hit_ratio_and_rss_drift_thresholds`

## Runner

- Script: `scripts/phase02-expanded-transport-persistence-check.sh`
- Report artifact: `ci-artifacts/phase02-expanded/phase02-expanded-acceptance-report.md`

Run:

```bash
bash scripts/phase02-expanded-transport-persistence-check.sh
```

# Phase 02 Main Transport + Persistence DoD Coverage

This document captures verification for the Phase 02 main Definition of Done transport/persistence core.

## Covered Definition of Done items

- QUIC primary path is production-usable with configurable flow-control profiles.
- WS fallback path supports equivalent control semantics and error mapping.
- Persistence/replay path uses bounded queues and deterministic overflow handling.
- Replay start-to-first-byte and persistence commit latency metrics are emitted.
- Fault-injection tests for packet loss and reconnect storms pass.
- Buffer pool is integrated in transport read/write loops.
- Data-plane packet metadata path is `rkyv`-encoded and validated before access.
- Behavioral conformance includes canonical golden-trace parity across QUIC/WS.
- `CommitPolicy` is implemented and benchmarked against p95/p99 commit latency targets.
- Replay stream obeys hard cap + client window without unbounded accumulation.

## Verification test mapping

- QUIC/WS semantics and flow-control:
  - `quic_handshake_connects_and_emits_connected_event`
  - `quic_stream_lifecycle_supports_send_recv_and_close`
  - `quic_flow_control_config_limits_new_streams`
  - `ws_handshake_connects_and_emits_connected_event`
  - `ws_stream_lifecycle_supports_send_recv_and_close`
  - `ws_flow_control_config_limits_new_streams`
- Parity and golden-trace conformance:
  - `conformance_harness_produces_parity_trace_for_quic_and_ws`
  - `conformance_suite_produces_identical_canonical_traces_for_quic_and_ws`
- Bounded persistence/replay:
  - `persistence_write_actor_reports_deterministic_queue_overflow`
  - `replay_stream_enforces_bounded_memory_limits_per_request`
  - `replay_large_stream_rss_stays_within_budget`
- Fault injection:
  - `packet_loss_chaos_profiles_keep_adapters_stable_and_reconnectable`
  - `reconnect_storm_multi_client_harness_bounds_retry_rate_and_queue_depth`
- Metrics and commit policy benchmark:
  - `metrics_endpoint_exposes_transport_and_persistence_counters`
  - `commit_policy_benchmark_reports_p95_p99_against_targets`
- Pool and metadata:
  - `quic_buffer_pool_p99_fresh_allocations_stays_within_plus_10_percent_baseline`
  - `ws_buffer_pool_p99_fresh_allocations_stays_within_plus_10_percent_baseline`
  - `metadata_header_round_trip_encodes_and_decodes_current_schema`
  - `metadata_header_compatibility_rejects_unsupported_versions`

## Runner

- Script: `scripts/phase02-main-transport-persistence-dod-check.sh`
- Report: `ci-artifacts/phase02-main-dod/phase02-main-dod-report.md`

Run:

```bash
bash scripts/phase02-main-transport-persistence-dod-check.sh
```

# Transport/Persistence Metrics Exporter (Phase 02)

Phase 02 exposes runtime transport and persistence metrics via a Prometheus-style text endpoint.

## Endpoint

- Path: `/metrics`
- Content type: `text/plain; version=0.0.4`
- Surface: `grip-edge` HTTP server

## Exported metrics (minimum set)

- `grip_transport_quic_connect_total`
- `grip_transport_quic_send_total`
- `grip_transport_quic_recv_total`
- `grip_transport_quic_drop_total`
- `grip_transport_ws_connect_total`
- `grip_transport_ws_send_total`
- `grip_transport_ws_recv_total`
- `grip_transport_ws_drop_total`
- `grip_persistence_commit_total`
- `grip_persistence_queue_depth`
- `grip_persistence_queue_depth_peak`
- `grip_persistence_queue_overflow_total`
- `grip_persistence_replay_started_total`
- `grip_persistence_replay_timeout_total`
- `grip_persistence_commit_latency_ms_bucket{le="..."}`
- `grip_persistence_commit_latency_ms_count`
- `grip_persistence_commit_latency_p95_ms`
- `grip_persistence_commit_latency_p99_ms`
- `grip_persistence_replay_start_to_first_byte_latency_ms_bucket{le="..."}`
- `grip_persistence_replay_start_to_first_byte_latency_ms_count`
- `grip_persistence_replay_start_to_first_byte_latency_p95_ms`
- `grip_persistence_replay_start_to_first_byte_latency_p99_ms`
- `grip_reconnect_retry_total`
- `grip_reconnect_needs_attention_total`
- `grip_introspection_latency_attribution_ms_bucket{latency_stage="..."}`
- `grip_introspection_latency_attribution_ms_count{latency_stage="..."}`
- `grip_introspection_latency_attribution_p99_ms{latency_stage="..."}`

## Staging visibility check

1. Deploy `grip-edge` to staging.
2. Generate transport and persistence activity (connect/send/replay).
3. Query metrics:

```bash
curl -s http://<staging-edge-host>:8787/metrics
```

4. Confirm metric names above are present and counters increase after repeated activity.

## Verification test

- `metrics_endpoint_exposes_transport_and_persistence_counters`

Suggested command:

```bash
cargo test --test transport_persistence_metrics_exporter -- --test-threads=1
```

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
- `grip_transport_ws_connect_total`
- `grip_transport_ws_send_total`
- `grip_transport_ws_recv_total`
- `grip_persistence_commit_total`
- `grip_persistence_queue_overflow_total`
- `grip_persistence_replay_started_total`
- `grip_persistence_replay_timeout_total`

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

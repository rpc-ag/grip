# Phase 03 Dashboards and Alerts

Phase 03 provisions latency/degradation dashboards and thresholded alert rules aligned with CTO release budgets.

## Provisioned assets

- Dashboard definitions: `ops/observability/phase03-dashboards.json`
- Alert rule definitions: `ops/observability/phase03-alert-rules.json`
- Synthetic drill input: `ops/observability/fixtures/phase03-alert-fire-drill.json`
- Synthetic drill runner: `scripts/phase03-synthetic-alert-drill.sh`

## Dashboard coverage

- Latency budget dashboard panels:
  - `Stream Open p99 (ms)` (`phase03_stream_open_p99_ms`, threshold `150ms`)
  - `Frame Decode p99 (ms)` (`phase03_frame_decode_p99_ms`, threshold `8ms`)
  - `Persistence Commit p99 (ms)` (`phase03_persistence_commit_p99_ms`, threshold `30ms`)
  - `Replay First-Byte p99 (ms)` (`phase03_replay_first_byte_p99_ms`, threshold `200ms`)
- Degradation dashboard panels:
  - `Queue Saturation (%)` (`phase03_queue_saturation_percent`, warn `90%`, critical `95%`)
  - `Memory Utilization (%)` (`phase03_memory_usage_percent`, warn `80%`, critical `85%`)
  - `FD Utilization (%)` (`phase03_fd_usage_percent`, warn `85%`, critical `90%`)
  - `Error Rate by Class` (decode error class counters)
  - `Degraded Mode State` (`phase03_degraded_mode_state`)

## Alert thresholds

- `phase03_stream_open_p99_latency_breach`: `> 150ms`
- `phase03_frame_decode_p99_latency_breach`: `> 8ms`
- `phase03_persistence_commit_p99_latency_breach`: `> 30ms`
- `phase03_replay_first_byte_p99_latency_breach`: `> 200ms`
- `phase03_queue_saturation_sustained`: `> 90%` for `30s`
- `phase03_memory_threshold_breach`: `> 85%` for `60s`
- `phase03_fd_threshold_breach`: `> 90%` for `60s`
- `phase03_degraded_mode_entry`: `>= 1` immediately

## Synthetic alert fire drill verification

Run:

```bash
PHASE03_ALERT_FIRE_DRILL_REPORT_PATH=ci-artifacts/phase03-observability/phase03-alert-fire-drill-report.md \
  scripts/phase03-synthetic-alert-drill.sh
```

The synthetic drill validates that the configured thresholds trigger the expected alerts and writes a report artifact.

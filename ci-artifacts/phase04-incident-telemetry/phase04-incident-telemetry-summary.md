# Phase 04 Incident Telemetry Bundle Summary

- `incident_id`: `INC-2026-02-16-001`
- `schema_version`: `v1.0`
- `profile`: `production`
- `source_commit`: `36fb3b67c96207e32ab3d849f4944e1c5b3710a0`
- `bundle_sha256`: `49dc8d7578e5d71123a2e30e0c5d5b3a030e0e822ba5893eb2438800c19030ba`

## Telemetry Signals

| Name | Value | Unit | Source |
| --- | --- | --- | --- |
| `error_rate_bps` | `140` | `bps` | `slo_gate` |
| `latency_p99_ms` | `220` | `ms` | `slo_gate` |
| `queue_saturation_bps` | `9300` | `bps` | `budget_alarm` |

## Artifact Manifest

| Logical Name | Relative Path | Size (bytes) | SHA-256 |
| --- | --- | ---: | --- |
| `budget_alarm_report` | `reports/phase04-budget-alarms-report.md` | `1900` | `c8918524536e67a9d3f445fb18cac9c4fc69eff72e9de912cde143e747bc7fcc` |
| `chaos_suite_report` | `reports/phase04-chaos-suite-report.md` | `1800` | `1f8d7a8ef2a4801808f28c5966d0e84df4a85828e8e3cafcb7148ea922329737` |
| `slo_gate_report` | `reports/phase04-slo-gate-report.md` | `2048` | `1e5f9ffcf48d958b935079e6b251ec4095ee0f3c7a224982e36e69029d67dbb5` |

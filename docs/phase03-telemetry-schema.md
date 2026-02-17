# Phase 03 Telemetry Schema

This document is the Phase 03 telemetry contract for metric names, label policy, and cardinality rules.

## Schema source of truth

- Runtime metric descriptors: `src/metrics/schema.rs`
- Schema version gauge: `grip_observability_schema_version`
- Current schema version: `1`

## Metric names

These metric names are contract-stable for Phase 03 and must not be renamed without schema-version migration notes:

- `grip_metrics_exporter_up`
- `grip_observability_schema_version`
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
- `grip_reconnect_retry_total`
- `grip_reconnect_needs_attention_total`
- `grip_decode_success_total`
- `grip_decode_error_malformed_total`
- `grip_decode_error_unsupported_version_total`
- `grip_decode_error_limit_exceeded_total`
- `grip_decode_error_internal_total`
- `grip_introspection_latency_attribution_ms` (histogram family: `_bucket`, `_sum`, `_count`)
- `grip_introspection_latency_attribution_p99_ms`

## Label policy

- Current exported Phase 03 runtime metrics are label-free (no dynamic labels attached).
- Future labels must be low-cardinality and allowlisted before emission.

Allowed label classes (when explicitly introduced with schema/version update):

- `transport_kind`: `quic`, `ws`
- `decode_error_class`: `malformed`, `unsupported_version`, `limit_exceeded`, `internal`
- `latency_stage`: `queue`, `process`, `io`, `persistence`, `backoff`, `total`
- `component`: fixed subsystem names only
- `state`: bounded enum-style states only

Forbidden label classes:

- `session_id`
- `stream_id`
- `peer`
- `request_id`
- `trace_id`
- `span_id`
- `correlation_id`
- `workspace_id`
- user-provided endpoint/domain/token values
- any unbounded free-form string

## Cardinality rules

- Per metric, each label key must have a bounded finite value set.
- Dynamic/user-controlled values are forbidden.
- Total series fan-out must remain bounded and predictable for OSS operator workloads.
- Any proposed label expansion requires:
  - explicit schema/version note
  - compatibility review for dashboards/alerts
  - platform + ops approval

## Review record

Review evidence is tracked in:

- `docs/reviews/phase03-telemetry-schema-review.md`

This review is required before treating the schema as release-ready for operational dashboards and alerts.

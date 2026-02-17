# Phase 03 Metrics Label Policy

Phase 03 enforces an explicit allowlist for metric labels to prevent cardinality blowups in production.

## Source of truth

- `src/metrics/label_policy.rs`
- wrapper types:
  - `MetricLabelKey`
  - `MetricLabelValue`
  - `MetricLabelSet`
- macro:
  - `metric_label_set!`

## Allowlisted keys

- `transport_kind` (`quic`, `ws`)
- `decode_error_class` (`malformed`, `unsupported_version`, `limit_exceeded`, `internal`)
- `component` (`transport`, `decode`, `persistence`, `replay`, `introspection`, `runtime`)
- `state` (`healthy`, `degraded`, `fatal`)
- `latency_stage` (`queue`, `process`, `io`, `persistence`, `backoff`, `total`)

## Forbidden label classes

The following key classes are blocked at policy boundaries:

- `session_id`
- `stream_id`
- `peer`
- `request_id`
- `trace_id`
- `span_id`
- `correlation_id`
- `workspace_id`
- endpoint/domain/token/user identifiers
- any unknown dynamic key

## Enforcement model

- typed wrappers are preferred for compile-time-safe label construction.
- external labels pass through `parse_external_label` / `try_insert_external`.
- duplicate keys are rejected.
- label count is bounded (`MAX_ALLOWLISTED_LABELS_PER_METRIC`).

## Verification

```bash
cargo test --test phase03_metric_label_policy -- --test-threads=1
```

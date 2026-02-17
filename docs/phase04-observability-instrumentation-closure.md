# Phase 04 Observability + Instrumentation DoD Closure

This closure verifies and closes two Phase 04 target-state Definition-of-Done items:

- `21` observability stack provides cost-safe high-cardinality controls and standardized telemetry contracts
- `24` async task instrumentation contract (`task_name`, `parent_id`) is continuously enforced and audited platform-wide

## Implementation anchors

- Cardinality-safe telemetry contract:
  - `src/metrics/label_policy.rs`
  - `src/metrics/schema.rs`
  - `docs/phase03-telemetry-schema.md`
  - `docs/phase03-metrics-label-policy.md`
- Async task instrumentation contract:
  - `src/runtime/task.rs`
  - `docs/spawn-instrumentation.md`
  - `tests/spawn_instrumentation.rs`

## Contract highlights

- Metric labels stay allowlisted and bounded; dynamic high-cardinality identity keys are rejected.
- Observability metrics schema remains centralized and versioned through `src/metrics/schema.rs`.
- `runtime_task` spans always include non-empty `task_name` and `parent_id`.
- Direct `tokio::spawn` use in `src/` is blocked outside the spawn wrapper.
- `runtime_task` span emission is centralized in `src/runtime/task.rs`.

## Verification suite

- `phase03_metric_label_policy`
- `phase03_metrics_latency_docs`
- `phase03_telemetry_schema_doc`
- `metrics_schema_snapshot`
- `metrics_dashboard_compatibility`
- `phase04_observability_profile_split`
- `phase04_observability_profile_split_doc`
- `phase04_observability_profile_split_runner`
- `spawn_instrumentation`
- `spawn_instrumentation_doc`
- `phase04_observability_instrumentation_closure_doc`
- `phase04_observability_instrumentation_closure_runner`

## Runner

- `scripts/phase04-observability-instrumentation-check.sh`

```bash
bash scripts/phase04-observability-instrumentation-check.sh
```

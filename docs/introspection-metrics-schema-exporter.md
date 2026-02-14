# Introspection Metrics Schema/Exporter (Phase 03)

Phase 03 extends the metrics exporter with centralized schema definitions and introspection decode
emitters.

## Central schema module

- `src/metrics/schema.rs`
- `METRIC_DESCRIPTORS` is the single source of truth for:
  - metric name
  - help text
  - metric type

## Exporter surface

- Path: `/metrics`
- Content type: `text/plain; version=0.0.4`
- Export renderer: `RuntimeMetrics::render_prometheus()`

## Added decode metrics

- `grip_decode_success_total`
- `grip_decode_error_malformed_total`
- `grip_decode_error_unsupported_version_total`
- `grip_decode_error_limit_exceeded_total`
- `grip_decode_error_internal_total`

## Schema version field + dashboard migration notes

- Added gauge: `grip_observability_schema_version`.
- Current schema version value: `1`.
- Existing metric names remain unchanged for compatibility with legacy dashboards.
- Migration rule for dashboards:
  - Legacy dashboards can continue querying existing metric names with no changes.
  - New dashboards should read `grip_observability_schema_version` and gate version-specific
    panels.
  - During migration, treat a missing `grip_observability_schema_version` metric as schema
    version `0` for backward compatibility.
- Compatibility tests:
  - `old_dashboards_keep_working_with_existing_metric_queries`
  - `new_dashboards_can_read_observability_schema_version`

## Metric snapshot verification

- `metrics_schema_snapshot_matches_centralized_descriptor_contract`
- `metrics_emitters_record_decode_success_and_classed_errors`

Suggested command:

```bash
cargo test --test metrics_schema_snapshot --test metrics_dashboard_compatibility -- --test-threads=1
```

## Staging dashboard validation

1. Deploy `grip-edge` with Phase 03 instrumentation to staging.
2. Generate decode traffic covering success + malformed + unsupported-version + limit-exceeded
   paths.
3. Query metrics:

```bash
curl -s http://<staging-edge-host>:8787/metrics
```

4. Confirm all decode metrics listed above are present and increase after repeated decode activity.

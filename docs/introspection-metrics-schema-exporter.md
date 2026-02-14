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

## Metric snapshot verification

- `metrics_schema_snapshot_matches_centralized_descriptor_contract`
- `metrics_emitters_record_decode_success_and_classed_errors`

Suggested command:

```bash
cargo test --test metrics_schema_snapshot -- --test-threads=1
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


# Phase 03 Latency Attribution Model

Phase 03 latency attribution decomposes request latency into bounded, stage-specific histograms.

## Source of truth

- `src/metrics/latency_attribution.rs`
- core types:
  - `LatencyAttributionSample`
  - `LatencyAttributionPipeline`
- exported metrics:
  - `grip_introspection_latency_attribution_ms` (histogram)
  - `grip_introspection_latency_attribution_p99_ms` (gauge by stage)

## Attribution stages

- `queue`
- `process`
- `io`
- `persistence`
- `backoff`
- `total`

`total` must equal the sum of the five component stages for each sample. Mismatches are rejected.

## Histogram model

- fixed, strictly increasing millisecond buckets
- `+Inf` bucket retained for every stage
- per-stage `_sum` and `_count` are emitted
- per-stage p99 is derived from histogram cumulative counts

## p99 triage workflow

1. Check `grip_introspection_latency_attribution_p99_ms{latency_stage="total"}` for breach.
2. Compare component stage p99 values to identify dominant contributor.
3. Validate decomposition integrity (`queue + process + io + persistence + backoff == total`).
4. Correlate dominant stage with queue depth, retries, and persistence/transport diagnostics.
5. Apply mitigation at the highest-contribution stage and re-check p99 drift.

## Report artifact

- `ci-artifacts/phase03-latency-cardinality/phase03-latency-attribution-report.md`

## Verification

```bash
cargo test --test phase03_latency_attribution -- --test-threads=1
```

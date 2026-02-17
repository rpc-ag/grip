# Phase 02 Resilience and Regression Test Closure

This closure groups the Phase 02 reliability/conformance test tasks with explicit runnable
verification.

## Covered plan tasks

- packet-loss simulation tests
- reconnect-storm tests
- persistence crash-recovery and replay correctness tests
- memory-bound replay tests
- allocator-churn regression tests (pooled buffer reuse)
- `rkyv` compatibility/validation tests
- deterministic golden-trace conformance tests

## Verification suites

- `packet_loss_chaos_profiles_keep_adapters_stable_and_reconnectable`
- `reconnect_storm_multi_client_harness_bounds_retry_rate_and_queue_depth`
- `persistence_crash_recovery_restores_committed_records_and_replay_consistency`
- `replay_large_stream_rss_stays_within_budget`
- `buffer_reuse_soak_meets_hit_ratio_and_rss_drift_thresholds`
- `metadata_header_compatibility_rejects_unsupported_versions`
- `metadata_header_malformed_corpus_rejects_deterministically_without_panic`
- `conformance_suite_produces_identical_canonical_traces_for_quic_and_ws`

## Runner

- `scripts/phase02-resilience-regression-check.sh`

```bash
bash scripts/phase02-resilience-regression-check.sh
```

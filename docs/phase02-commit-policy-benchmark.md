# Phase 02 CommitPolicy Benchmark

This document defines the reproducible benchmark used to validate persistence `CommitPolicy`
latency behavior in Phase 02.

## Profiles

- `low-latency-durable`: `max_batch_items=32`, `max_batch_delay=2ms`, `fsync_mode=EveryBatch`
- `balanced-durable` (default): `max_batch_items=128`, `max_batch_delay=8ms`, `fsync_mode=EveryBatch`
- `throughput-durable`: `max_batch_items=256`, `max_batch_delay=16ms`, `fsync_mode=EveryBatch`

## Option semantics and tuning guidance

- `max_batch_items`
  - lower values reduce queueing delay and usually improve tail latency under low/medium load
  - higher values can improve throughput but increase queueing contribution to p95/p99
- `max_batch_delay`
  - lower delay enforces faster commit release cadence with lower latency variance
  - higher delay allows larger batches under bursty load but can inflate tail latency
- `fsync_mode`
  - `EveryBatch` is the Phase 02 production-safe default for deterministic durability semantics
  - alternate fsync strategies require explicit benchmark + durability evidence before adoption

Tuning policy:

1. Keep `balanced-durable` as baseline.
2. Change one parameter at a time.
3. Re-run `commit_policy_benchmark_reports_p95_p99_against_targets`.
4. Reject configurations that violate p95/p99 targets or create unstable variance.

## Targets

- Commit p99 target: `<= 30ms` (CTO release budget)
- Commit p95 target: `<= 20ms` (CTO safety margin chosen for earlier drift detection)

The benchmark hard-gates `balanced-durable` against both targets and reports all profiles.

## Benchmark test

- `commit_policy_benchmark_reports_p95_p99_against_targets`

Default report artifact:

- `ci-artifacts/phase02-commit-policy/commit-policy-benchmark-report.md`

## Runner

- Script: `scripts/phase02-commit-policy-benchmark-check.sh`

Run:

```bash
bash scripts/phase02-commit-policy-benchmark-check.sh
```

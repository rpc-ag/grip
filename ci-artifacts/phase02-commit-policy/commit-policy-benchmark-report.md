# Phase 02 CommitPolicy Benchmark Report

Targets:
- commit p95 <= 20.0ms
- commit p99 <= 30.0ms

Scenario:
- iterations per profile: 2048
- payload bytes: 256
- fsync mode: EveryBatch

| profile | max_batch_items | max_batch_delay_ms | iterations | payload_bytes | throughput_ops_per_sec | commit_p95_ms | commit_p99_ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| low-latency-durable | 32 | 2 | 2048 | 256 | 655342.6 | 0.174 (PASS) | 0.205 (PASS) |
| balanced-durable | 128 | 8 | 2048 | 256 | 1106852.9 | 0.289 (PASS) | 0.290 (PASS) |
| throughput-durable | 256 | 16 | 2048 | 256 | 1078793.5 | 0.552 (PASS) | 0.555 (PASS) |

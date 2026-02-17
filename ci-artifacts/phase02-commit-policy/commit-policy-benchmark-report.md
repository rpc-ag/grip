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
| low-latency-durable | 32 | 2 | 2048 | 256 | 1035804.0 | 0.074 (PASS) | 0.079 (PASS) |
| balanced-durable | 128 | 8 | 2048 | 256 | 1152639.8 | 0.237 (PASS) | 0.243 (PASS) |
| throughput-durable | 256 | 16 | 2048 | 256 | 1140708.8 | 0.530 (PASS) | 0.543 (PASS) |

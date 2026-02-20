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
| low-latency-durable | 32 | 2 | 2048 | 256 | 1038846.7 | 0.094 (PASS) | 0.114 (PASS) |
| balanced-durable | 128 | 8 | 2048 | 256 | 1091199.9 | 0.262 (PASS) | 0.265 (PASS) |
| throughput-durable | 256 | 16 | 2048 | 256 | 1193096.4 | 0.505 (PASS) | 0.514 (PASS) |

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
| low-latency-durable | 32 | 2 | 2048 | 256 | 896443.7 | 0.079 (PASS) | 0.083 (PASS) |
| balanced-durable | 128 | 8 | 2048 | 256 | 964577.7 | 0.299 (PASS) | 0.301 (PASS) |
| throughput-durable | 256 | 16 | 2048 | 256 | 985010.3 | 0.590 (PASS) | 0.606 (PASS) |

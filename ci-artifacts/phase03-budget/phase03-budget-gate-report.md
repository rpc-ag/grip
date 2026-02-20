# Phase 03 Budget Gate Load Report

Scale: 1
Hard limit: 256 MiB

## Scenario

- stream-open iterations per adapter: 32
- frame-decode iterations: 512
- persistence-commit iterations: 256
- replay-first-byte iterations: 64

## Gate Results

| Gate | Observed | Budget | Status |
| --- | ---: | ---: | --- |
| stream_open_p99_ms | 0.163 ms | <= 150.0 ms | PASS |
| frame_decode_p99_ms | 0.004 ms | <= 8.0 ms | PASS |
| persistence_commit_p99_ms | 10.190 ms | <= 30.0 ms | PASS |
| replay_first_byte_p99_ms | 0.059 ms | <= 200.0 ms | PASS |
| memory_peak_ratio | 0.0133 | <= 0.70 | PASS |

## Memory Details

- peak_rss_kib: 3488
- rss_drift_percent_from_start: 22.47%

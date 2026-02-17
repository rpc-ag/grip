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
| stream_open_p99_ms | 0.110 ms | <= 150.0 ms | PASS |
| frame_decode_p99_ms | 0.003 ms | <= 8.0 ms | PASS |
| persistence_commit_p99_ms | 10.242 ms | <= 30.0 ms | PASS |
| replay_first_byte_p99_ms | 0.082 ms | <= 200.0 ms | PASS |
| memory_peak_ratio | 0.0134 | <= 0.70 | PASS |

## Memory Details

- peak_rss_kib: 3520
- rss_drift_percent_from_start: 24.29%

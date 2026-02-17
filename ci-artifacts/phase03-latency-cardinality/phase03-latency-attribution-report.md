# Phase 03 Latency Attribution Summary

| stage | samples | p99_ms | max_ms | sum_ms |
| --- | ---: | ---: | ---: | ---: |
| queue | 4 | 4 | 4 | 10 |
| process | 4 | 8 | 8 | 22 |
| io | 4 | 8 | 8 | 26 |
| persistence | 4 | 16 | 11 | 37 |
| backoff | 4 | 16 | 13 | 39 |
| total | 4 | 64 | 40 | 134 |


```text
# HELP grip_introspection_latency_attribution_ms Latency attribution decomposition histogram in milliseconds.
# TYPE grip_introspection_latency_attribution_ms histogram
grip_introspection_latency_attribution_ms_bucket{latency_stage="queue",le="1"} 1
grip_introspection_latency_attribution_ms_bucket{latency_stage="queue",le="2"} 2
grip_introspection_latency_attribution_ms_bucket{latency_stage="queue",le="4"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="queue",le="8"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="queue",le="16"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="queue",le="32"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="queue",le="64"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="queue",le="128"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="queue",le="256"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="queue",le="512"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="queue",le="1024"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="queue",le="2048"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="queue",le="4096"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="queue",le="8192"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="queue",le="+Inf"} 4
grip_introspection_latency_attribution_ms_sum{latency_stage="queue"} 10
grip_introspection_latency_attribution_ms_count{latency_stage="queue"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="process",le="1"} 0
grip_introspection_latency_attribution_ms_bucket{latency_stage="process",le="2"} 0
grip_introspection_latency_attribution_ms_bucket{latency_stage="process",le="4"} 1
grip_introspection_latency_attribution_ms_bucket{latency_stage="process",le="8"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="process",le="16"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="process",le="32"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="process",le="64"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="process",le="128"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="process",le="256"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="process",le="512"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="process",le="1024"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="process",le="2048"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="process",le="4096"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="process",le="8192"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="process",le="+Inf"} 4
grip_introspection_latency_attribution_ms_sum{latency_stage="process"} 22
grip_introspection_latency_attribution_ms_count{latency_stage="process"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="io",le="1"} 0
grip_introspection_latency_attribution_ms_bucket{latency_stage="io",le="2"} 0
grip_introspection_latency_attribution_ms_bucket{latency_stage="io",le="4"} 0
grip_introspection_latency_attribution_ms_bucket{latency_stage="io",le="8"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="io",le="16"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="io",le="32"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="io",le="64"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="io",le="128"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="io",le="256"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="io",le="512"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="io",le="1024"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="io",le="2048"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="io",le="4096"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="io",le="8192"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="io",le="+Inf"} 4
grip_introspection_latency_attribution_ms_sum{latency_stage="io"} 26
grip_introspection_latency_attribution_ms_count{latency_stage="io"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="persistence",le="1"} 0
grip_introspection_latency_attribution_ms_bucket{latency_stage="persistence",le="2"} 0
grip_introspection_latency_attribution_ms_bucket{latency_stage="persistence",le="4"} 0
grip_introspection_latency_attribution_ms_bucket{latency_stage="persistence",le="8"} 1
grip_introspection_latency_attribution_ms_bucket{latency_stage="persistence",le="16"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="persistence",le="32"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="persistence",le="64"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="persistence",le="128"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="persistence",le="256"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="persistence",le="512"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="persistence",le="1024"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="persistence",le="2048"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="persistence",le="4096"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="persistence",le="8192"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="persistence",le="+Inf"} 4
grip_introspection_latency_attribution_ms_sum{latency_stage="persistence"} 37
grip_introspection_latency_attribution_ms_count{latency_stage="persistence"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="backoff",le="1"} 0
grip_introspection_latency_attribution_ms_bucket{latency_stage="backoff",le="2"} 0
grip_introspection_latency_attribution_ms_bucket{latency_stage="backoff",le="4"} 0
grip_introspection_latency_attribution_ms_bucket{latency_stage="backoff",le="8"} 1
grip_introspection_latency_attribution_ms_bucket{latency_stage="backoff",le="16"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="backoff",le="32"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="backoff",le="64"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="backoff",le="128"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="backoff",le="256"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="backoff",le="512"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="backoff",le="1024"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="backoff",le="2048"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="backoff",le="4096"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="backoff",le="8192"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="backoff",le="+Inf"} 4
grip_introspection_latency_attribution_ms_sum{latency_stage="backoff"} 39
grip_introspection_latency_attribution_ms_count{latency_stage="backoff"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="total",le="1"} 0
grip_introspection_latency_attribution_ms_bucket{latency_stage="total",le="2"} 0
grip_introspection_latency_attribution_ms_bucket{latency_stage="total",le="4"} 0
grip_introspection_latency_attribution_ms_bucket{latency_stage="total",le="8"} 0
grip_introspection_latency_attribution_ms_bucket{latency_stage="total",le="16"} 0
grip_introspection_latency_attribution_ms_bucket{latency_stage="total",le="32"} 2
grip_introspection_latency_attribution_ms_bucket{latency_stage="total",le="64"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="total",le="128"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="total",le="256"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="total",le="512"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="total",le="1024"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="total",le="2048"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="total",le="4096"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="total",le="8192"} 4
grip_introspection_latency_attribution_ms_bucket{latency_stage="total",le="+Inf"} 4
grip_introspection_latency_attribution_ms_sum{latency_stage="total"} 134
grip_introspection_latency_attribution_ms_count{latency_stage="total"} 4
# HELP grip_introspection_latency_attribution_p99_ms P99 latency attribution by stage in milliseconds.
# TYPE grip_introspection_latency_attribution_p99_ms gauge
grip_introspection_latency_attribution_p99_ms{latency_stage="queue"} 4
grip_introspection_latency_attribution_p99_ms{latency_stage="process"} 8
grip_introspection_latency_attribution_p99_ms{latency_stage="io"} 8
grip_introspection_latency_attribution_p99_ms{latency_stage="persistence"} 16
grip_introspection_latency_attribution_p99_ms{latency_stage="backoff"} 16
grip_introspection_latency_attribution_p99_ms{latency_stage="total"} 64

```

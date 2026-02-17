# Phase 03 Synthetic Alert Fire Drill Report

Scenario: phase03 synthetic alert fire drill

| Alert | Severity | Threshold | Status | Description |
| --- | --- | --- | --- | --- |
| phase03_stream_open_p99_latency_breach | critical | > 150 (0s) | TRIGGERED | Stream open p99 exceeded 150ms. |
| phase03_frame_decode_p99_latency_breach | critical | > 8 (0s) | TRIGGERED | Frame decode p99 exceeded 8ms. |
| phase03_persistence_commit_p99_latency_breach | critical | > 30 (0s) | TRIGGERED | Persistence commit p99 exceeded 30ms. |
| phase03_replay_first_byte_p99_latency_breach | critical | > 200 (0s) | TRIGGERED | Replay first-byte p99 exceeded 200ms. |
| phase03_queue_saturation_sustained | critical | > 90 (30s) | TRIGGERED | Queue saturation stayed above 90% for at least 30 seconds. |
| phase03_memory_threshold_breach | critical | > 85 (60s) | TRIGGERED | Memory usage exceeded 85% of configured hard limit for at least 60 seconds. |
| phase03_fd_threshold_breach | critical | > 90 (60s) | TRIGGERED | FD usage exceeded 90% of configured hard limit for at least 60 seconds. |
| phase03_degraded_mode_entry | critical | >= 1 (0s) | TRIGGERED | Runtime entered degraded mode. |

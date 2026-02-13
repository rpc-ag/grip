# Overload Response Mapping (Phase 02)

Phase 02 defines explicit overload status/error mappings by boundary.

| Boundary | Status | Error code | Help |
|---|---|---|---|
| ingress | `503 Service Unavailable` | `INGRESS_OVERLOAD` | Reduce request burst or retry with backoff. |
| persistence write queue | `429 Too Many Requests` | `PERSISTENCE_QUEUE_OVERFLOW` | Slow producers or increase write queue capacity. |
| replay stream backpressure timeout | `503 Service Unavailable` | `REPLAY_BACKPRESSURE_TIMEOUT` | Retry replay with smaller window or lower rate. |

## Notes

- Ingress overload responses are returned as stable JSON envelopes (`api_version`, `error.code`, `error.message`, `error.help`).
- Persistence overload mapping is exposed from `PersistenceError::overload_mapping()`.
- Replay overload mapping is exposed from `ReplayMetrics::overload_mapping()` when timeout-based backpressure occurs.


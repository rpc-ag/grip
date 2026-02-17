# Phase 01 Actor Ownership and Queue Capacity Architecture

This architecture note defines actor ownership boundaries and queue capacity defaults for the Phase 01 control-plane runtime.

## Actor Ownership Model

Each control-plane state domain has exactly one mutable owner actor. Cross-domain interactions use typed messages through bounded inboxes.

| Actor | Owned mutable domain | Boundary contract |
|---|---|---|
| `conn_supervisor` | connection/session admission + lifecycle authority | receives connection control commands and emits typed lifecycle outcomes |
| `stream_registry` | stream index ownership and transition authority | receives stream-open/close/update commands and emits stream state events |
| `persistence_worker` | persistence write/replay scheduling ownership | receives persistence intents and emits durable commit/replay outcomes |
| `introspection_worker` | diagnostics snapshot ownership | receives introspection queries and emits bounded diagnostic payloads |

## Queue Capacity Table

Mailbox capacity presets are profile-based (`dev`, `default`, `high-throughput`).

| Actor | dev | default | high-throughput |
|---|---:|---:|---:|
| `conn_supervisor` | 128 | 512 | 2048 |
| `stream_registry` | 256 | 1024 | 4096 |
| `persistence_worker` | 256 | 1024 | 4096 |
| `introspection_worker` | 64 | 256 | 1024 |

## Overflow Strategy per Boundary

| Boundary class | Example boundaries | Overflow strategy | Operator-visible signal |
|---|---|---|---|
| `control-plane` | actor inboxes above | reject-on-overflow (no silent drops) | actor-specific `RuntimeError::MailboxOverflow` code |
| `data-plane` | frame egress/transport buffering | backpressure (bounded wait) | queue depth and write-latency saturation |
| `telemetry` | metrics/log fanout channels | lossy shedding for non-critical events | drop counters + sampled warnings |
| `introspection` | decode/reflection work queues | degrade/drop diagnostic workload | degraded-mode signal and bounded queue saturation |
| `replay` | replay producer windows | suspend producer until budget recovers | replay window saturation signal |

## Operational Notes

- Phase 01 control-plane mailboxes use non-lossy reject-on-overflow behavior.
- Capacity changes require budget-derivation review (`ADR 0005`) and overload-class validation (`ADR 0002`).
- Lock and ownership exceptions follow `ADR 0006` and the lock hierarchy policy.

## References

- `docs/operator-runbook.md`
- `docs/adr/0002-tiered-overload-strategy.md`
- `docs/adr/0005-global-resource-budget-derivation.md`
- `docs/adr/0006-actor-ownership-and-locking-rules.md`
- `docs/lock-hierarchy-policy.md`

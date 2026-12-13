# Phases Index

This index expands the canonical implementation plan in `init.md` into execution-ready phase documents.

CTO decision log for unresolved items: [cto-decisions-2026-02-13.md](./cto-decisions-2026-02-13.md)
CTO implementation playbook for task execution: [task-implementation-notes-2026-02-13.md](./task-implementation-notes-2026-02-13.md)

| Phase | Original | Expanded | Outcome summary |
|---|---|---|---|
| Phase 00 — OSS MVP (Better) | [phase-00-oss-mvp.md](./phase-00-oss-mvp.md) | N/A | Defines a practical, self-hostable MVP focused on CLI UX (`clap`), actionable diagnostics (`miette`), live status (`ratatui`), and foundational governance artifacts (`docs/adr`, `RED_LINES.md`). |
| Phase 01 — Correctness Kernel | [phase-01-correctness-kernel.md](./phase-01-correctness-kernel.md) | [phase-01-correctness-kernel-expanded.md](./phase-01-correctness-kernel-expanded.md) | Establishes typed domain invariants, typestate session flow, standardized actor trait contracts, explicit supervision/drain semantics, hard resource budgets, fairness controls, and mandatory task span instrumentation. |
| Phase 02 — Transport + Persistence | [phase-02-transport-persistence.md](./phase-02-transport-persistence.md) | [phase-02-transport-persistence-expanded.md](./phase-02-transport-persistence-expanded.md) | Delivers QUIC/WS deterministic trace parity, pooled-buffer hot paths (`sharded-slab`), mandatory `rkyv` metadata handling, explicit commit policy/replay caps, and resilience under network faults. |
| Phase 03 — Introspection + Observability | [phase-03-introspection-observability.md](./phase-03-introspection-observability.md) | [phase-03-introspection-observability-expanded.md](./phase-03-introspection-observability-expanded.md) | Adds bounded introspection/decode visibility, cardinality-safe telemetry policy, latency attribution, deterministic chaos mode, internal event logging, and property/fuzz hardening with release budgets. |
| Phase 04 — Perfect OSS Alternative (Target-State) | [phase-04-perfect-oss-alternative.md](./phase-04-perfect-oss-alternative.md) | [phase-04-perfect-oss-alternative-expanded.md](./phase-04-perfect-oss-alternative-expanded.md) | Captures the long-horizon path to exceed ngrok with multi-region consistency contracts, process-isolated plugins, idempotent control-plane APIs, governance, migration tooling, and operational excellence. |

| Phase 05 — Browser SSH Sharing (Draft) | [phase-05-browser-ssh-sharing.md](./phase-05-browser-ssh-sharing.md) | Draft | Outlines a local agent, browser terminal, owner watcher, and consent-aware command visibility. |

## Phase References

- Phase 01 actor ownership and locking contract: [ADR 0006 - Actor Ownership and Locking Rules](../docs/adr/0006-actor-ownership-and-locking-rules.md)
- Phase 01 overload class contract: [ADR 0002 - Tiered Overload Strategy](../docs/adr/0002-tiered-overload-strategy.md)
- Phase 01 global budget contract: [ADR 0005 - Global Resource Budget Derivation Contract](../docs/adr/0005-global-resource-budget-derivation.md)
- Phase 01 supervision contract: [ADR 0007 - Supervision Policy and Escalation Semantics](../docs/adr/0007-supervision-policy-and-escalation.md)
- Phase 01 ownership/capacity architecture note: [Phase 01 Actor Ownership and Queue Capacity Architecture](../docs/phase01-actor-ownership-capacity-architecture.md)
- Phase 01 lock order policy: [Lock Hierarchy Policy (Phase 01)](../docs/lock-hierarchy-policy.md)

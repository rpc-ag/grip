# Phases Index

This index expands the canonical implementation plan in `init.md` into execution-ready phase documents.

| Phase | Original | Expanded | Outcome summary |
|---|---|---|---|
| Phase 00 — OSS MVP (Better) | [phase-00-oss-mvp.md](./phase-00-oss-mvp.md) | N/A | Defines a practical, self-hostable MVP focused on CLI UX, tunnel lifecycle, auth, ingress routing, and fast operator onboarding. |
| Phase 01 — Correctness Kernel | [phase-01-correctness-kernel.md](./phase-01-correctness-kernel.md) | [phase-01-correctness-kernel-expanded.md](./phase-01-correctness-kernel-expanded.md) | Establishes typed domain invariants, actor runtime contracts, and deterministic graceful shutdown. |
| Phase 02 — Transport + Persistence | [phase-02-transport-persistence.md](./phase-02-transport-persistence.md) | [phase-02-transport-persistence-expanded.md](./phase-02-transport-persistence-expanded.md) | Delivers QUIC/WS semantic parity, bounded persistence/replay pipelines, and resilience under network faults. |
| Phase 03 — Introspection + Observability | [phase-03-introspection-observability.md](./phase-03-introspection-observability.md) | [phase-03-introspection-observability-expanded.md](./phase-03-introspection-observability-expanded.md) | Adds bounded introspection/decode visibility, production telemetry, and property/fuzz hardening with release budgets. |
| Phase 04 — Perfect OSS Alternative (Target-State) | [phase-04-perfect-oss-alternative.md](./phase-04-perfect-oss-alternative.md) | [phase-04-perfect-oss-alternative-expanded.md](./phase-04-perfect-oss-alternative-expanded.md) | Captures the long-horizon path to exceed ngrok with multi-region reliability, governance, migration tooling, and operational excellence. |

## Phase References

- Phase 01 actor ownership and locking contract: [ADR 0006 - Actor Ownership and Locking Rules](../docs/adr/0006-actor-ownership-and-locking-rules.md)

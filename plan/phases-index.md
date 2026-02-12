# Phases Index

This index expands the canonical implementation plan in `init.md` into execution-ready phase documents.

1. [Phase 01 — Correctness Kernel](./phase-01-correctness-kernel.md)  
   Establishes type-safe domain foundations, actorized bounded-concurrency runtime skeleton, typed errors, and deterministic graceful shutdown.

2. [Phase 02 — Transport + Persistence](./phase-02-transport-persistence.md)  
   Delivers QUIC+WS transport semantics parity, persistence/replay mechanics, and explicit backpressure instrumentation under fault conditions.

3. [Phase 03 — Introspection + Observability](./phase-03-introspection-observability.md)  
   Adds protocol-aware introspection, production telemetry, and CI-integrated property/fuzz hardening to validate latency and memory budgets.

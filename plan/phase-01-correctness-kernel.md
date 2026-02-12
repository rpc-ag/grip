# Phase 01 — Correctness Kernel

## Executive intent
- Establish a correctness-first core so invalid operational states are unrepresentable in types and state transitions.
- Put explicit failure semantics in place through a typed error hierarchy rather than ad-hoc string errors.
- Stand up an actorized runtime skeleton with bounded channels and clear ownership to eliminate shared-state contention.
- Implement deterministic shutdown behavior with deadline-bounded draining and observable outcomes.

## Outcomes and success criteria
- Core protocol/domain identifiers are represented as Rust newtypes (`SessionId`, `StreamId`, `Port`, etc.) and used at module boundaries.
- Connection lifecycle transitions are implemented as an enum-backed state machine with validated transitions.
- Top-level `GripError` and sub-error enums are wired across control-plane boundaries with source preservation.
- Actor skeleton components (`ConnSupervisor`, `StreamRegistry`, `PersistenceWorker`, `IntrospectionWorker`) communicate via bounded channels only.
- Graceful shutdown integration tests pass without panic and with deterministic ordering.
- Bounded-memory soak run demonstrates no unbounded queue growth and no panic paths.

### Definition of Done
- [ ] No `.unwrap()`/`.expect()` remains in production runtime paths for phase-owned modules.
- [ ] All actor inboxes and internal work queues have explicit capacities and overflow behavior.
- [ ] Shutdown flow is driven by a shared cancellation primitive and deadline-enforced drain logic.
- [ ] Integration tests cover normal shutdown and forced-timeout shutdown.
- [ ] CI for touched crates runs `rustfmt` and `clippy` and fails on warnings where practical.

## Scope
### In scope
- Domain newtypes and protocol state-machine foundations.
- Error taxonomy design and adoption at major subsystem boundaries.
- Actor scaffolding and channel contracts.
- Graceful shutdown path and observability summary event.

### Out of scope
- Full QUIC/WS transport feature parity implementation.
- Full persistence/replay feature completeness.
- Reflection/decode pipeline depth and dashboards.

## Architecture and Rust implementation notes
- **Crate/workspace boundaries**
  - If not already present, isolate core domain in a low-dependency crate/module (e.g., `core`/`domain`) used by transport and persistence layers.
  - Keep actor orchestration in a runtime crate/module (e.g., `runtime`), avoiding circular dependencies.
- **API boundaries and types**
  - Define strong IDs using tuple newtypes and `NonZero*` primitives where indicated.
  - Define explicit actor command enums per worker (e.g., `StreamRegistryCmd`) with typed response channels for query paths.
- **Error strategy**
  - Use `thiserror` for `GripError` + subsystem enums; reserve `anyhow` for binary edge only (if used at all).
  - Attach context at subsystem boundaries and preserve source errors for traceability.
- **Async strategy**
  - Use Tokio task-per-actor model with bounded `tokio::mpsc`.
  - For any CPU-heavy transforms discovered in this phase, gate `spawn_blocking` with semaphore limits.
  - Standardize cancellation with `tokio_util::sync::CancellationToken`.
- **Serialization**
  - Keep hot-path packet headers allocation-light; prefer borrowed or `Bytes`-based payload interfaces.
- **Observability**
  - Add tracing spans on actor message handling and shutdown phases.
  - Emit counters for dropped/overflowed messages by actor and reason.
- **Security basics**
  - Ensure token-like types avoid accidental plaintext `Debug`; add redaction wrappers where needed.

## Work breakdown (issue-sized)
### Engineering
- [ ] Define core newtypes and invariants — compilable domain module (backend engineer) — include constructors/`TryFrom` validation.
- [ ] Implement connection state machine enum and transition API — transition-checked model (backend engineer) — invalid transitions return typed errors.
- [ ] Introduce `GripError` taxonomy and subsystem mapping — error modules wired at boundaries (backend engineer) — preserve `source` chains.
- [ ] Build actor skeleton for four control-plane workers — runnable runtime graph (backend engineer) — bounded channels required.
- [ ] Implement explicit backpressure mapping on channel overflow — deterministic overload responses (backend engineer) — no silent drops on control-plane.
- [ ] Implement graceful shutdown coordinator — ordered drain + hard timeout fallback (backend engineer) — produce final summary event.

### Testing & Quality
- [ ] Add state-machine unit tests — transition matrix assertions (test engineer) — include illegal transition cases.
- [ ] Add actor overflow tests — bounded-channel overflow behaviors verified (test engineer) — ensure policy matches spec.
- [ ] Add shutdown integration tests — clean drain and forced-timeout paths (test engineer) — assert no panics and expected logs/events.
- [ ] Add bounded-memory soak harness (short-run in CI, long-run in nightly) — queue growth checks (test engineer) — fail on unbounded growth.

### DevOps / Delivery
- [ ] Enforce formatting and lint gates — CI jobs for `cargo fmt --check` and `cargo clippy` (platform engineer) — deny warnings for phase-owned crates if feasible.
- [ ] Add overflow-check CI profile — overflow checks enabled in CI test profile (platform engineer).
- [ ] Add test artifacts capture for shutdown traces — retained logs/traces for failures (platform engineer).

### Documentation
- [ ] Document actor ownership model and queue capacity table — `docs/` architecture note (tech lead) — include overflow strategy per boundary.
- [ ] Document lock hierarchy policy — explicit ordering and "no lock across await" rule (tech lead).
- [ ] Document shutdown state diagram — operator runbook section (tech lead).

## Dependencies
- **Internal dependencies**
  - None upstream; this phase is foundational for all later phases.
- **External dependencies**
  - Rust crates: `thiserror`, `tokio`, `tokio-util`, `tracing`, optionally `bytes`.
  - Team alignment on queue capacity defaults and overload semantics.

## Risks and mitigations
- Risk: Overly broad error enums become hard to maintain.
  - Mitigation: Keep subsystem-local enums with narrow variants; compose upward into `GripError`.
- Risk: Actor API churn slows downstream phases.
  - Mitigation: Stabilize command/event contracts early and version internal messages when needed.
- Risk: Shutdown deadlocks due to hidden await+lock interactions.
  - Mitigation: Audit for lock usage in async code and add timeouts around all drain waits.

## Test plan
- Unit tests: newtype constructors, conversion failures, state transition legality matrix.
- Integration tests: actor startup/shutdown lifecycle, overflow signaling, cancellation propagation.
- E2E / system tests: bounded-memory soak scenario with synthetic load and controlled shutdown.
- Non-functional tests (load, soak, security): panic-free stress run; basic secret redaction checks in logs.

## Rollout / migration plan (if applicable)
- Introduce under internal runtime feature flags if required to preserve existing behavior during migration.
- Roll out actor-by-actor replacement of shared mutable state.
- Keep rollback path by preserving old runtime entrypoint until parity tests pass.

## Open questions
- Q: What are default per-actor queue capacities for dev/default/high-throughput profiles?
  - Default assumption if unanswered: define conservative defaults in config and tune with benchmark data.
- Q: Should any control-plane message class be lossy, or must all be reject-on-overflow?
  - Default assumption if unanswered: control-plane is non-lossy and returns explicit overload errors.
- Q: Is `DashMap` currently required for any read-mostly shared metadata?
  - Default assumption if unanswered: avoid shared maps in this phase; use command/query actor calls.

## Notes for future phases
- Defer full transport protocol implementation details to Phase 02.
- Defer persistence schema tuning and replay performance work to Phase 02.
- Defer full reflection/decode and observability dashboard work to Phase 03.

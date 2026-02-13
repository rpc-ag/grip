# Phase 01 — Correctness Kernel (Expanded)

> Source: phase-01-correctness-kernel.md
> Last expanded: 2026-02-12
> Intent: This document expands the original phase with execution details. It does not change scope.

## 0) Original phase (verbatim)
```markdown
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
```

## 1) Executive intent
- Build a correctness kernel that prevents bad states by construction; runtime checks are only backup, not primary defense.
- Stabilize actor contracts now so every later phase can build on fixed command/event boundaries.
- Make failure semantics explicit and machine-actionable through typed errors, not string matching.
- Ship deterministic shutdown behavior with hard deadlines so operators can trust service stop/start under pressure.
- Enforce bounded queues everywhere in control-plane flow to guarantee memory behavior remains predictable.

## 2) Outcomes and success criteria
### Acceptance criteria
- All boundary APIs use strong newtypes (`SessionId`, `StreamId`, `Port`) and reject invalid values at construction time.
- State machine transition table is encoded once and covered by test matrix with 100% transition-branch coverage.
- `GripError` exposes stable top-level variants; each subsystem maps into it while preserving `source`.
- All four core actors run with explicit bounded inbox capacity and documented overflow policy per command category.
- Shutdown run emits final summary event with drain counts, timed-out components, and elapsed milliseconds.
- Soak run (minimum 30 minutes) shows stable queue depth ceilings and no panic/abort paths.

### Definition of Done
- [ ] `cargo clippy --all-targets --all-features -- -D warnings` passes for phase-owned crates.
- [ ] `cargo test --all-targets` passes including shutdown and overflow integration tests.
- [ ] No `.unwrap()` / `.expect()` in production code under runtime/domain modules.
- [ ] Queue capacity table exists and is linked from docs and config defaults.
- [ ] Shutdown contract is documented with normal/forced timeout behavior and operator-facing logs.
- [ ] Error taxonomy document maps each public error code to trigger condition and remediation hint.

## 3) Scope control
### In scope
- Domain invariants via newtypes and conversion APIs.
- Connection lifecycle finite-state machine and legal transition enforcement.
- Actor scaffold for supervisor/registry/persistence/introspection workers with bounded channels.
- Cancellation-token based coordinated shutdown with deadline fallback.

### Out of scope
- Transport protocol implementation details (QUIC/WS wire semantics).
- Persistence schema optimization and replay throughput tuning.
- Deep introspection decode logic and dashboards.

### Explicit non-goals
- Rewriting business logic beyond what is required to introduce typed boundaries.
- Introducing speculative abstractions for yet-unknown transports.
- Implementing high-risk micro-optimizations before baseline correctness is proven.

## 4) Technical plan (Rust-first)
### Architecture decisions
- Use actor ownership as the only mutability model for control-plane state; no shared mutable maps across actors.
- Keep `domain` module dependency-light and free of Tokio/runtime concerns.
- Use typed command enums + `oneshot` responders for query interactions to avoid stringly-typed RPC patterns.
- Encode shutdown lifecycle as explicit states (`Running`, `Draining`, `Terminating`, `Stopped`) for observability and tests.

### Rust implementation notes
- Workspace layout:
  - `crates/domain`: IDs, invariants, state machine, shared error traits.
  - `crates/runtime`: actor tasks, command routing, cancellation/shutdown coordinator.
  - `crates/app` (or binary): wiring, config parsing, signal handling.
- Module boundaries:
  - `domain::id`, `domain::state`, `domain::error`
  - `runtime::actor::{conn_supervisor,stream_registry,persistence,introspection}`
  - `runtime::shutdown`
- Type sketch:
  - `pub struct SessionId(NonZeroU64);`
  - `pub enum ConnState { Init, Handshaking, Active, Draining, Closed }`
  - `pub enum ConnEvent { HandshakeOk, HandshakeErr, BeginDrain, ClosedAck }`
  - `pub enum GripError { Domain(DomainError), Runtime(RuntimeError), Transport(TransportError) }`
- Error handling:
  - `thiserror` enums at module boundaries; avoid opaque boxed errors internally.
  - Map subsystem errors at boundary adapters; keep domain errors pure and deterministic.
- Async model:
  - Tokio task-per-actor with bounded `mpsc`; no unbounded channels.
  - Deadlines via `tokio::time::timeout`; cancellation via `CancellationToken`.
  - Backpressure strategy: reject new commands with typed overload error once queue is full.
- Observability:
  - `tracing::instrument` on actor handlers and shutdown stages.
  - Counters: `actor_inbox_overflow_total`, `shutdown_timeout_total`; gauges: `actor_inbox_depth`.
- Security basics:
  - Redact token-bearing fields with wrapper types implementing redacted `Debug`.

## 5) Work breakdown into tickets
### Engineering
- [x] Ticket: Define ID newtypes and validation constructors — Deliverable: `domain::id` module with `TryFrom` and serde support — Verify: unit tests reject invalid zero/out-of-range values. (done 2026-02-13, commit fb6618319efeb31f5e058a37c61f4cccc3261d2d, tests: `cargo test domain::id::tests` pass)
- [x] Ticket: Implement connection FSM transition API — Deliverable: transition function/table and illegal transition errors — Verify: transition matrix tests for all state/event pairs. (done 2026-02-13, commit 21476b7f0f478d55fe5be4f67f8a52d2f3de7e16, tests: `cargo test domain::connection_fsm::tests` pass)
- [x] Ticket: Introduce typed error hierarchy — Deliverable: `GripError` + subsystem enums with `source` propagation — Verify: integration test asserts top-level error mapping for representative failures. (done 2026-02-13, commit cc603493eab9fe6b18063fedd67f74e67e163a2d, tests: `cargo test --test error_taxonomy` pass)
- [x] Ticket: Implement actor skeleton graph — Deliverable: runnable supervisor that starts/stops four workers — Verify: integration test asserts startup order and graceful termination. (done 2026-02-13, commit 4f946459c9b93788d955a4b13258fa6a578f1abf, tests: `cargo test --test actor_skeleton_graph` pass)
- [x] Ticket: Define shared `Actor` trait contract — Deliverable: one runtime actor lifecycle API — Verify: all core workers compile against the trait. (done 2026-02-13, commit 6f8a55f3a24c5b71737820c873fb2973f79853a5, tests: `cargo test --lib core_workers_compile_against_actor_trait` pass)
- [x] Ticket: Add bounded queue/backpressure policy — Deliverable: queue capacities in config + overflow mappings — Verify: overload tests assert deterministic error code per actor. (done 2026-02-13, commit 70d2d81b9de88920f04212430202cad66961e631, tests: `cargo test --test actor_overflow` pass)
- [x] Ticket: Build shutdown coordinator — Deliverable: cancellation fanout + deadline-bounded drain + summary event — Verify: normal and forced timeout integration tests. (done 2026-02-13, commit 75b5f7593370a03f1bb04012d0d0220a31dc5b44, tests: `cargo test --test shutdown_coordinator` pass)
- [x] Ticket: Implement typestate session transitions — Deliverable: `Session<Handshaking|Active|Draining>` API — Verify: compile-fail/usage tests for invalid transitions. (done 2026-02-13, commit 3f021989d7f674e1799914e8ec17d4d0cf6b2032, tests: `cargo test --doc session && cargo test domain::session::tests` pass)

- [x] Ticket: Add `miette` diagnostics to operator-facing errors — Deliverable: code/help enriched error reporting — Verify: snapshot tests on representative failures. (done 2026-02-13, commit 14d8eabf8d6270a265548fbf16bc0394490d249a, tests: `cargo test --test operator_error_snapshot` pass)
- [x] Ticket: Enforce spawn instrumentation wrapper — Deliverable: shared helper for `task_name` + `parent_id` spans — Verify: tracing integration test fails on missing fields. (done 2026-02-13, commit c10e04e83da5ed4fa2e951d5b6eb935dcf69bee3, tests: `cargo test --test spawn_instrumentation` pass)
### Testing & Quality
- [x] Ticket: Add property tests for ID/state invariants — Deliverable: `proptest` suite (if already present) or deterministic table tests — Verify: repeatable CI run with fixed seed. (done 2026-02-13, commit 108d7689b369815e0a4636e9676aae72880748da, tests: `cargo test --test id_state_invariants` pass)
- [x] Ticket: Add actor overflow tests — Deliverable: harness that fills inboxes to capacity — Verify: no panic, explicit overflow errors, stable memory. (done 2026-02-13, commit 42d0c46802a69fd1502e12dfa51b1514e9d8694d, tests: `cargo test --test actor_overflow -- --test-threads=1` pass)
- [x] Ticket: Add shutdown race tests — Deliverable: tests covering in-flight commands during shutdown — Verify: no deadlocks and expected cancellation outcomes. (done 2026-02-13, commit 3919a6fc57d0c714b91d6be992bc5074f95ebf1a, tests: `cargo test --test shutdown_coordinator -- --test-threads=1` pass)
- [x] Ticket: Add short soak test profile — Deliverable: CI-compatible bounded-memory soak target — Verify: queue depth plateau and no growth trend. (done 2026-02-13, commit 8e5d3e990c0cd3b6e02a544d08e4fc09d7a341dd, tests: `cargo test --test bounded_memory_soak -- --test-threads=1 && cargo test runtime::soak::tests -- --test-threads=1` pass)
- [x] Ticket: Add typestate API tests — Deliverable: compile-time guard coverage for invalid transitions — Verify: negative compile tests or doctest compile-fail checks. (done 2026-02-13, commit 1cf311da342932c39f613cc2425ccd92a8e6ada6, tests: `cargo test --test typestate_api -- --test-threads=1` pass)
- [x] Ticket: Add task-span metadata checks — Deliverable: trace assertions for `task_name`/`parent_id` — Verify: failing test on missing metadata. (done 2026-02-13, commit 6abfbf7b68728be022832d4cfd4d8f39c40f1d5d, tests: `cargo test --test spawn_instrumentation -- --test-threads=1` pass)

### DevOps / Delivery
- [x] Ticket: Enforce Rust house gates — Deliverable: CI jobs for fmt, clippy `-D warnings`, test — Verify: failing lint blocks merge. (done 2026-02-13, commit 81f5e646c52ba8dfc6a4fa44219f7b5c4a902a7b, tests: `cargo test --test rust_house_gates_ci -- --test-threads=1` pass)
- [x] Ticket: Capture failing test artifacts — Deliverable: shutdown/overflow trace artifacts attached in CI — Verify: artifact links appear on failed runs. (done 2026-02-13, commit 2d72a9ea967b8c63d7cb0f189aa0460d98267334, tests: `cargo test --test rust_house_gates_ci -- --test-threads=1` pass)
- [x] Ticket: Add profile-specific capacity config — Deliverable: dev/default/high-throughput capacity presets — Verify: config smoke tests load each profile. (done 2026-02-13, commit 2ded698633ff4718b8396f4d51a0a9228ff8f415, tests: `cargo test --test mailbox_capacity_profile_config -- --test-threads=1 && cargo test runtime::actor_graph::tests -- --test-threads=1` pass)

- [x] Ticket: Add async-debug profile tooling — Deliverable: `console-subscriber` wiring and runbook — Verify: engineers can inspect actor runtime with `tokio-console`. (done 2026-02-13, commit c15abb7a2a37c77657eb8afccc034c97558fb4a7, tests: `cargo test --test async_debug_profile_tooling -- --test-threads=1 && cargo test --test feature_profiles_doc -- --test-threads=1 && cargo check --bin grip-edge && cargo test runtime::async_debug::tests -- --test-threads=1` pass)
### Docs / Developer Experience
- [x] Ticket: Author actor ownership ADR — Deliverable: architecture doc with ownership and lock rules — Verify: reviewed and linked from phase index. (done 2026-02-13, commit 269d2af02baa14d83d479c9d0ab9dba81e898832, tests: `cargo test --test actor_ownership_adr -- --test-threads=1 && cargo test --test adr_structure -- --test-threads=1 && cargo test --test adr_authoring_guide -- --test-threads=1` pass)
- [x] Ticket: Publish queue capacity table — Deliverable: per-actor capacity + overflow behavior matrix — Verify: operator runbook includes table. (done 2026-02-13, commit 83787f024a87b8f00b917abaf9e14f074e4e793a, tests: `cargo test --test queue_capacity_runbook_doc -- --test-threads=1 && cargo test --test mailbox_capacity_profile_config -- --test-threads=1` pass)
- [x] Ticket: Document shutdown runbook — Deliverable: step-by-step operator actions for graceful/forced stop — Verify: dry-run performed in staging. (done 2026-02-13, commit 33a117dab9edcbf149d28b19e5a3b53f70d561f1, tests: `cargo test --test shutdown_runbook_doc -- --test-threads=1 && cargo test --test shutdown_coordinator -- --test-threads=1` pass)

## 6) Dependencies
- On earlier phases: none; this is the base.
- External dependencies: `tokio`, `tokio-util`, `thiserror`, `tracing`, optional `bytes`; CI support for soak profile.

## 7) Risks and mitigations
- Risk: error enum growth becomes noisy and brittle.
  - Mitigation: keep subsystem errors local and map upward only at boundaries.
  - Early warning signal: frequent cross-module edits to shared top-level error types.
- Risk: actor contract churn blocks downstream teams.
  - Mitigation: freeze command/event contracts after first green conformance run.
  - Early warning signal: repeated breaking changes to actor enums during sprint.
- Risk: hidden await+lock deadlocks during drain.
  - Mitigation: no lock held across await; add timeout guards and deadlock-focused tests.
  - Early warning signal: shutdown test intermittency or timeout spikes.

## 8) Test plan
- Unit: ID constructors, conversion failures, state transition legality.
- Integration: actor startup/shutdown lifecycle, overflow mapping, cancellation fanout.
- E2E: bounded-memory soak with synthetic command load and timed shutdown.
- Performance/reliability: queue depth plateau checks, panic-free stress.
- Security: verify redaction behavior in logs for token-like fields.

## 9) Rollout, migration, and rollback (if applicable)
- Rollout steps: ship behind runtime feature flag, enable in canary, then default profile.
- Migration/backfill: move one subsystem at a time to actor ownership; maintain compatibility adapters during transition.
- Rollback strategy: keep legacy runtime entrypoint and config switch until parity suite is consistently green.

## 10) Open questions (and default assumptions)
- Q: What capacity values should be used for each actor per environment?
  - Default assumption if unanswered: start conservative (`256` control-plane, `1024` telemetry) and tune from staging metrics.
- Q: Are any control-plane messages allowed to drop?
  - Default assumption if unanswered: none; reject with explicit overload error.
- Q: Is shared concurrent map access required in this phase?
  - Default assumption if unanswered: no; actor queries only.

## 11) Hand-off notes to next phase
- Defer transport wire-level implementation and handshake specifics to Phase 02.
- Preserve stable actor command/event contracts for transport adapter integration.
- Do not break `GripError` top-level variants; next phases may only add scoped sub-variants.

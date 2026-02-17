# Phase 01 — Correctness Kernel

## Executive intent
- Establish a correctness-first core so invalid operational states are unrepresentable in types and state transitions.
- Put explicit failure semantics in place through a typed error hierarchy rather than ad-hoc string errors.
- Stand up an actorized runtime skeleton with bounded channels and clear ownership to eliminate shared-state contention.
- Implement deterministic shutdown behavior with deadline-bounded draining and observable outcomes.

## Outcomes and success criteria
- Core protocol/domain identifiers are represented as Rust newtypes (`SessionId`, `StreamId`, `Port`, etc.) and used at module boundaries.
- Connection/session lifecycle transitions are enforced via typestate for core protocol flow, with enum-backed state maps only where typestate is impractical.
- Top-level `GripError` and sub-error enums are wired across control-plane boundaries with source preservation.
- Actor skeleton components (`ConnSupervisor`, `StreamRegistry`, `PersistenceWorker`, `IntrospectionWorker`) communicate via bounded channels only.
- Global resource budget contract is defined and actor capacities are derived (not hand-tuned ad hoc).
- Actor supervision strategy is explicit per worker (`Fatal`, `RestartWithBackoff`, `Escalate`).
- Graceful shutdown integration tests pass without panic and with deterministic ordering.
- Bounded-memory soak run demonstrates no unbounded queue growth and no panic paths.

### Definition of Done
- [x] No `.unwrap()`/`.expect()` remains in production runtime paths for phase-owned modules. (done 2026-02-17, tests: `bash scripts/phase01-definition-of-done-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] All actor inboxes and internal work queues have explicit capacities and overflow behavior. (done 2026-02-17, tests: `cargo test --test actor_skeleton_graph --test actor_overflow --test runtime_budget_contract -- --test-threads=1` pass; `bash scripts/phase01-definition-of-done-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Actor runtime uses one shared `Actor` trait (`inbox_capacity`, `handle`, `on_shutdown`, `run`) across control-plane workers. (done 2026-02-17, tests: `cargo test runtime::actor_graph::tests::core_workers_compile_against_actor_trait --lib -- --test-threads=1` pass; `bash scripts/phase01-definition-of-done-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Mailbox mode transitions are explicit (`Running -> Draining -> RejectingNew -> Stopped`). (done 2026-02-17, tests: `cargo test --test mailbox_mode_transitions -- --test-threads=1` pass; `bash scripts/phase01-definition-of-done-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Shutdown flow is driven by a shared cancellation primitive and deadline-enforced drain logic. (done 2026-02-17, tests: `cargo test --test shutdown_coordinator -- --test-threads=1` pass; `bash scripts/phase01-definition-of-done-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Integration tests cover normal shutdown and forced-timeout shutdown. (done 2026-02-17, tests: `cargo test --test shutdown_coordinator -- --test-threads=1` pass; `bash scripts/phase01-definition-of-done-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] CI for touched crates runs `rustfmt` and `clippy` and fails on warnings for phase-owned crates. (done 2026-02-17, tests: `cargo test --test rust_house_gates_ci -- --test-threads=1` pass; `bash scripts/phase01-definition-of-done-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] All `tokio::spawn` callsites are instrumented with tracing fields `task_name` and `parent_id` (`parent_id="root"` when no parent span exists). (done 2026-02-17, tests: `cargo test --test spawn_instrumentation --test spawn_instrumentation_doc -- --test-threads=1` pass; `bash scripts/phase01-definition-of-done-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Config loader rejects invalid resource-budget combinations. (done 2026-02-17, tests: `cargo test --test config_budget_validation -- --test-threads=1` pass; `bash scripts/phase01-definition-of-done-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Mailbox saturation guardrail emits warning/degrade signal when sustained >90% capacity. (done 2026-02-17, tests: `cargo test --test saturation_guardrail -- --test-threads=1` pass; `bash scripts/phase01-definition-of-done-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)

## Scope
### In scope
- Domain newtypes and protocol state-machine foundations.
- Typestate model for session/auth lifecycle (`Session<Handshaking>`, `Session<Active>`, `Session<Draining>`).
- Error taxonomy design and adoption at major subsystem boundaries.
- Actor scaffolding and channel contracts.
- Global resource budget model and capacity derivation rules.
- Overload tiering ADR and fairness quotas for core actor scheduling.
- Graceful shutdown path and observability summary event.

### Out of scope
- Full QUIC/WS transport feature parity implementation.
- Full persistence/replay feature completeness.
- Reflection/decode pipeline depth and dashboards.

## Architecture and Rust implementation notes
- **Crate/workspace boundaries**
  - Isolate core domain in a low-dependency crate/module (e.g., `core`/`domain`) used by transport and persistence layers; if absent, create it in this phase.
  - Keep actor orchestration in a runtime crate/module (e.g., `runtime`), avoiding circular dependencies.
- **API boundaries and types**
  - Define strong IDs using tuple newtypes and `NonZero*` primitives where indicated.
  - Define explicit actor command enums per worker (e.g., `StreamRegistryCmd`) with typed response channels for query paths.
  - Introduce a shared `Actor` trait in runtime crate to standardize bounded inbox configuration and lifecycle behavior.
  - Use typestate for core session flow; compile-time invalid state transitions are preferred over runtime checks.
  - Encode actor supervision policy (`SupervisionStrategy`) in actor registration/wiring.
  - Add explicit actor runtime mode enum (`Running`, `Draining`, `RejectingNew`, `Stopped`).
- **Error strategy**
  - Use `thiserror` for `GripError` + subsystem enums; `anyhow` is allowed only at binary edges and forbidden in internal subsystem boundaries.
  - For operator-facing errors, implement `miette::Diagnostic` with stable codes and remediation hints.
  - Attach context at subsystem boundaries and preserve source errors for traceability.
- **Async strategy**
  - Use Tokio task-per-actor model with bounded `tokio::mpsc`.
  - For any CPU-heavy transforms discovered in this phase, gate `spawn_blocking` with semaphore limits.
  - Standardize cancellation with `tokio_util::sync::CancellationToken`.
  - Every spawned task must attach tracing span metadata: `task_name` and `parent_id`; use `parent_id="root"` when no parent span exists.
  - Define isolation pools contract now: I/O runtime and blocking pool are implemented in this phase; introspection and plugin/policy pools are defined as interfaces with explicit quotas and activated in later phases.
- **Resource and fairness strategy**
  - Define global caps: sessions, streams/session, inflight frames/stream, memory budget, FD budget.
  - Derive queue capacities from global caps; disallow arbitrary capacity overrides.
  - Add per-session token-bucket quota hooks to avoid single-tenant/session starvation.
  - Avoid work-stealing behavior that violates per-session fairness guarantees.
- **Serialization**
  - Keep hot-path packet headers allocation-light; prefer borrowed or `Bytes`-based payload interfaces.
- **Observability**
  - Add tracing spans on actor message handling and shutdown phases.
  - Emit counters for dropped/overflowed messages by actor and reason.
  - Enable `console-subscriber`/`tokio-console` in local debug profile for actor queue/task diagnostics.
  - Emit mailbox saturation metrics with fixed guardrails: warning at `>90%` for `30s` sustained, degraded mode at `>95%` for `60s` sustained.
- **Security basics**
  - Ensure token-like types avoid accidental plaintext `Debug`; add redaction wrappers where needed.

## Work breakdown (issue-sized)
### Engineering
- [x] Define core newtypes and invariants — compilable domain module (backend engineer) — include constructors/`TryFrom` validation. (done 2026-02-17, tests: `cargo test domain::id::tests --lib -- --test-threads=1` pass; `bash scripts/phase01-runtime-foundation-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Implement typestate session flow and supporting state transition API — transition-checked model (backend engineer) — invalid transitions are compile-time or typed runtime errors. (done 2026-02-17, tests: `cargo test --test typestate_api -- --test-threads=1` pass; `bash scripts/phase01-runtime-foundation-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Introduce `GripError` taxonomy and subsystem mapping — error modules wired at boundaries (backend engineer) — preserve `source` chains. (done 2026-02-17, tests: `cargo test --test error_taxonomy --test operator_error_snapshot -- --test-threads=1` pass; `bash scripts/phase01-runtime-foundation-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Build shared runtime `Actor` trait and skeleton for four control-plane workers — runnable runtime graph (backend engineer) — bounded channels required. (done 2026-02-17, tests: `cargo test runtime::actor_graph::tests::core_workers_compile_against_actor_trait --lib -- --test-threads=1` pass; `cargo test --test actor_skeleton_graph -- --test-threads=1` pass; `bash scripts/phase01-runtime-foundation-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Implement explicit backpressure mapping on channel overflow — deterministic overload responses (backend engineer) — no silent drops on control-plane. (done 2026-02-17, tests: `cargo test --test actor_overflow --test overload_response_mapping -- --test-threads=1` pass; `bash scripts/phase01-runtime-foundation-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Implement graceful shutdown coordinator — ordered drain + hard timeout fallback (backend engineer) — produce final summary event. (done 2026-02-17, tests: `cargo test --test shutdown_coordinator -- --test-threads=1` pass; `bash scripts/phase01-runtime-foundation-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Define global resource budget contract — central budget model + derived capacities (backend engineer). (done 2026-02-17, tests: `cargo test --test config_budget_validation --test runtime_budget_contract -- --test-threads=1` pass; `bash scripts/phase01-runtime-policy-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Implement actor supervision strategy wiring — per-actor `Fatal/RestartWithBackoff/Escalate` behavior (backend engineer). (done 2026-02-17, tests: `cargo test --test supervision_policy --test actor_supervision_wiring -- --test-threads=1` pass; `bash scripts/phase01-runtime-policy-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Implement actor mailbox mode transitions — `Running/Draining/RejectingNew/Stopped` with deterministic rejections (backend engineer). (done 2026-02-17, tests: `cargo test --test mailbox_mode_transitions -- --test-threads=1` pass; `bash scripts/phase01-runtime-policy-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Add overload tiering ADR implementation scaffold — class-based overload behavior routing (backend engineer). (done 2026-02-17, tests: `cargo test --test overload_tiering_runtime_scaffold --test actor_overflow --test overload_response_mapping -- --test-threads=1` pass; `bash scripts/phase01-runtime-policy-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Implement fairness hooks — per-session token bucket and quota checks in control-plane ingress (backend engineer). (done 2026-02-17, tests: `cargo test --test control_plane_ingress_fairness --test fairness_starvation -- --test-threads=1` pass; `bash scripts/phase01-runtime-safety-hooks-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Implement runtime isolation pool scaffolding — I/O, blocking, introspection, plugin/policy pool contracts + saturation metrics (backend engineer). (done 2026-02-17, tests: `cargo test --test isolation_pool_contract --test isolation_pool_saturation -- --test-threads=1` pass; `bash scripts/phase01-runtime-safety-hooks-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Implement budget invariant metrics/assertions — runtime checks for sessions/streams/memory/fd ceilings (backend engineer). (done 2026-02-17, tests: `cargo test --test budget_invariant_metrics --test runtime_budget_contract -- --test-threads=1` pass; `bash scripts/phase01-runtime-safety-hooks-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Add operator-facing diagnostic metadata on domain/runtime errors — `miette` codes/help for CLI/reporting surfaces (backend engineer). (done 2026-02-17, tests: `cargo test --test error_taxonomy --test operator_error_snapshot --test runtime_diagnostics_metadata -- --test-threads=1` pass; `bash scripts/phase01-runtime-diagnostics-instrumentation-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Add spawn wrapper/macro enforcing tracing fields (`task_name`, `parent_id`) on all runtime task creation (backend engineer). (done 2026-02-17, tests: `cargo test --test spawn_instrumentation --test spawn_instrumentation_doc -- --test-threads=1` pass; `bash scripts/phase01-runtime-diagnostics-instrumentation-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)

### Testing & Quality
- [x] Add state-machine unit tests — transition matrix assertions (test engineer) — include illegal transition cases. (done 2026-02-17, tests: `cargo test domain::connection_fsm::tests --lib -- --test-threads=1` pass; `bash scripts/phase01-correctness-testing-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Add actor overflow tests — bounded-channel overflow behaviors verified (test engineer) — ensure policy matches spec. (done 2026-02-17, tests: `cargo test --test actor_overflow -- --test-threads=1` pass; `bash scripts/phase01-correctness-testing-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Add shutdown integration tests — clean drain and forced-timeout paths (test engineer) — assert no panics and expected logs/events. (done 2026-02-17, tests: `cargo test --test shutdown_coordinator -- --test-threads=1` pass; `bash scripts/phase01-correctness-testing-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Add bounded-memory soak harness (short-run in CI, long-run in nightly) — queue growth checks (test engineer) — fail on unbounded growth. (done 2026-02-17, tests: `cargo test --test bounded_memory_soak -- --test-threads=1` pass; `bash scripts/phase01-correctness-testing-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Add compile-time and runtime tests for typestate guarantees (test engineer) — no invalid transition API available on wrong state types. (done 2026-02-17, tests: `cargo test --test typestate_api -- --test-threads=1` pass; `bash scripts/phase01-correctness-testing-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Add instrumentation coverage test for task span metadata (test engineer) — fail if `task_name`/`parent_id` is missing. (done 2026-02-17, tests: `cargo test --test spawn_instrumentation --test spawn_instrumentation_doc -- --test-threads=1` pass; `bash scripts/phase01-correctness-testing-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Add config-validation tests for resource budget math and invalid-capacity rejection (test engineer). (done 2026-02-17, tests: `cargo test --test config_budget_validation -- --test-threads=1` pass; `bash scripts/phase01-runtime-safety-guards-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Add supervision policy tests for fatal/restart/escalate paths (test engineer). (done 2026-02-17, tests: `cargo test --test supervision_policy -- --test-threads=1` pass; `bash scripts/phase01-runtime-safety-guards-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Add starvation/fairness tests where one noisy session cannot block others (test engineer). (done 2026-02-17, tests: `cargo test --test fairness_starvation -- --test-threads=1` pass; `bash scripts/phase01-runtime-safety-guards-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Add sustained-high-queue tests verifying >90% saturation guardrail behavior (test engineer). (done 2026-02-17, tests: `cargo test --test saturation_guardrail -- --test-threads=1` pass; `bash scripts/phase01-runtime-safety-guards-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Add pool-saturation tests validating detection and overload signaling across isolation pools (test engineer). (done 2026-02-17, tests: `cargo test --test isolation_pool_saturation -- --test-threads=1` pass; `bash scripts/phase01-runtime-safety-guards-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)

### DevOps / Delivery
- [x] Enforce formatting and lint gates — CI jobs for `cargo fmt --check` and `cargo clippy` (platform engineer) — deny warnings for phase-owned crates. (done 2026-02-17, tests: `cargo test --test rust_house_gates_ci -- --test-threads=1` pass; `bash scripts/phase01-devops-delivery-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Add overflow-check CI profile — overflow checks enabled in CI test profile (platform engineer). (done 2026-02-17, tests: `cargo test --test rust_house_gates_ci -- --test-threads=1` pass; `bash scripts/phase01-devops-delivery-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Add test artifacts capture for shutdown traces — retained logs/traces for failures (platform engineer). (done 2026-02-17, tests: `cargo test --test rust_house_gates_ci -- --test-threads=1` pass; `bash scripts/phase01-devops-delivery-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Add local async-debug profile wiring — `console-subscriber` config and runbook for Phase 01 actor debugging (platform engineer). (done 2026-02-17, tests: `cargo test --test async_debug_profile_tooling --test feature_profiles_doc -- --test-threads=1` pass; `bash scripts/phase01-devops-delivery-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)

### Documentation
- [x] Document actor ownership model and queue capacity table — `docs/` architecture note (tech lead) — include overflow strategy per boundary. (done 2026-02-17, tests: `cargo test --test phase01_actor_ownership_capacity_doc --test queue_capacity_runbook_doc --test actor_ownership_adr -- --test-threads=1` pass; `bash scripts/phase01-documentation-contracts-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Publish overload tiering ADR (control-plane/data-plane/telemetry/introspection/replay) (tech lead). (done 2026-02-17, tests: `cargo test --test overload_tiering_adr -- --test-threads=1` pass; `bash scripts/phase01-documentation-contracts-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Publish global resource budget contract and derivation formulas (tech lead). (done 2026-02-17, tests: `cargo test --test global_resource_budget_adr -- --test-threads=1` pass; `bash scripts/phase01-documentation-contracts-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Publish supervision policy ADR and crash/restart escalation semantics (tech lead). (done 2026-02-17, tests: `cargo test --test supervision_policy_adr --test adr_structure -- --test-threads=1` pass; `bash scripts/phase01-documentation-contracts-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Document lock hierarchy policy — explicit ordering and "no lock across await" rule (tech lead). (done 2026-02-17, tests: `cargo test --test lock_hierarchy_policy_doc -- --test-threads=1` pass; `bash scripts/phase01-documentation-contracts-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Document shutdown state diagram — operator runbook section (tech lead). (done 2026-02-17, tests: `cargo test --test shutdown_runbook_doc -- --test-threads=1` pass; `bash scripts/phase01-documentation-contracts-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)

## Dependencies
- **Internal dependencies**
  - None upstream; this phase is foundational for all later phases.
- **External dependencies**
  - Rust crates: `thiserror`, `miette`, `tokio`, `tokio-util`, `tracing`, `console-subscriber` (debug profile), `governor` for token-bucket enforcement (replacement only via ADR + benchmark evidence), feature-gated `bytes` (off by default; enabled only when profiling justifies it).
  - Team alignment on queue capacity defaults and overload semantics.

## Risks and mitigations
- Risk: Overly broad error enums become hard to maintain.
  - Mitigation: Keep subsystem-local enums with narrow variants; compose upward into `GripError`.
- Risk: Actor API churn slows downstream phases.
  - Mitigation: Stabilize command/event contracts early and version internal messages on every breaking contract change.
- Risk: Shutdown deadlocks due to hidden await+lock interactions.
  - Mitigation: Audit for lock usage in async code and add timeouts around all drain waits.

## Test plan
- Unit tests: newtype constructors, conversion failures, state transition legality matrix.
- Integration tests: actor startup/shutdown lifecycle, overflow signaling, cancellation propagation.
- E2E / system tests: bounded-memory soak scenario with synthetic load and controlled shutdown.
- Non-functional tests (load, soak, security): panic-free stress run; basic secret redaction checks in logs.

## Rollout / migration plan
- Introduce under internal runtime feature flags during migration to preserve existing behavior.
- Roll out actor-by-actor replacement of shared mutable state.
- Keep rollback path by preserving old runtime entrypoint until parity tests pass.

## Decisions (CTO, 2026-02-13)
- Default actor inbox capacities are fixed:

| Actor | dev | default | high-throughput |
|---|---:|---:|---:|
| `ConnSupervisor` | 128 | 512 | 2048 |
| `StreamRegistry` | 256 | 1024 | 4096 |
| `PersistenceWorker` | 256 | 1024 | 4096 |
| `IntrospectionWorker` | 64 | 256 | 1024 |

- Control-plane messages are non-lossy; overflow behavior is reject-on-overflow with explicit typed overload errors.
- `DashMap` is not part of the Phase 01 core flow; actor command/query remains the default access model.
- Typestate is mandatory now for auth/session-critical transitions; full-lifecycle expansion is incremental in later phases.
- Saturation guardrails are fixed: warn at `>90%` for `30s` sustained, degrade at `>95%` for `60s` sustained.
- `bytes` remains feature-gated and disabled by default for this phase; enable only with profiling evidence on hot paths.

## Notes for future phases
- Defer full transport protocol implementation details to Phase 02.
- Defer persistence schema tuning and replay performance work to Phase 02.
- Defer full reflection/decode and observability dashboard work to Phase 03.

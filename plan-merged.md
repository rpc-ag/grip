File: plan/init.md
# Operational Architecture Revision: Project Grip (Rust-First, Failure-Intolerant)
## CTO/Principal Rust Audit + Rebuilt Plan

## 1. Executive Constraints (Non-Negotiable)
Grip is a low-latency control/data-plane system. We design for **predictable tail latency**, **bounded memory**, and **no panic paths in production**.

Hard constraints:
- No implicit unbounded queues.
- No `.unwrap()` / `.expect()` in runtime paths.
- No blocking syscalls on async executors.
- No architecture that requires coarse `Arc<Mutex<T>>` around hot shared state.
- Backpressure is explicit at every ingress/egress boundary.
- Every spawned async task is instrumented with a tracing span that includes `task_name` and `parent_id` (when parent exists).
- System-wide resource ceilings are explicit, validated at startup, and enforced at runtime.

---

## 2. Architectural Audit of Prior Plan (Problems Found)

### 2.1 Ownership & Contention Risks
The original architecture implied shared mutable state between tunnel transport, protocol decode, logging, and UI replay. In Rust, this usually degenerates into:
- `Arc<Mutex<SessionMap>>`
- `Arc<RwLock<ConnState>>`
- global caches with lock contention under high stream fan-out

**Risk:** lock convoying and latency spikes under burst load; accidental lock ordering deadlocks during shutdown.

### 2.2 I/O Model Ambiguity
The prior plan did not isolate CPU-bound work from async I/O tasks:
- protocol decode + reflection metadata transforms may become CPU-heavy
- replay and persistence need strict async file model

**Risk:** starving Tokio reactor threads and introducing event-loop jitter.

### 2.3 Protocol & Allocation Concerns
The previous `ControlPacket` used `String` in hot packets (`token: String`), causing unavoidable heap allocations and copies in handshake paths.

**Risk:** avoidable alloc churn, inconsistent memory profile, and weak type guarantees.

### 2.4 Reliability Gaps
Failure-mode coverage was under-specified:
- FD exhaustion behavior undefined
- network partitions and reconnection policy unspecified
- integer bounds/overflow strategy absent
- graceful shutdown semantics incomplete

---

## 3. Rebuilt System Architecture (Correct-by-Construction)

### 3.1 Concurrency Model: Actorized, Sharded, Bounded
Use a **message-passing architecture** with ownership-local state.

#### Control-plane actors
- `ConnSupervisor`: owns remote edge connectivity + reconnect state machine.
- `StreamRegistry`: owns stream lifecycle table (sharded by `stream_id % N`).
- `PersistenceWorker`: owns redb writes and replay indexing.
- `IntrospectionWorker`: owns grpc reflection cache.

Each actor has:
- single mutable owner task
- bounded `tokio::mpsc` inbox (`capacity` explicitly configured)
- drop strategy (`TrySendError::Full`) translated into domain backpressure error

Actor lifecycle is standardized through a shared runtime trait:
- `Actor::inbox_capacity() -> usize` is mandatory and wired from config profiles.
- `Actor::handle()` is the only message execution entry point.
- `Actor::on_shutdown()` provides deterministic cleanup hook.
- `Actor::run()` harness owns the receive loop and centralized error telemetry.

Supervision policy is explicit per actor:
- `SupervisionStrategy::Fatal` (process exit for invariant-critical actors).
- `SupervisionStrategy::RestartWithBackoff` (bounded restart attempts with jittered backoff).
- `SupervisionStrategy::Escalate` (bubble failure to supervisor for policy decision).
- actor panic is treated as supervised failure event (never silent task death).

Each actor implements explicit mailbox mode transitions:
- `Running` -> `Draining` -> `RejectingNew` -> `Stopped`
- once `Draining` begins, new commands are rejected deterministically and `drain_started` event is emitted.

This removes coarse locks from hot paths. For cross-actor lookups:
- prefer command/query channels
- if read-mostly shared map is unavoidable, use `DashMap` with shard-aware keys and bounded key cardinality

### 3.2 Locking Policy (If Locks Are Unavoidable)
Priority order:
1. lock-free / actor ownership
2. `parking_lot::{Mutex,RwLock}` with strict ordering
3. `std::sync` only where poisoning semantics are intentionally desired

Global lock hierarchy (must be documented in code):
`ConfigLock < SessionMetaLock < ReplayIndexLock`

Never hold a lock across `.await`.

### 3.3 Async I/O Discipline
- Network I/O: Tokio + Quinn async only.
- File I/O: `tokio::fs` and async streaming adapters.
- CPU-heavy decode/transforms: `tokio::task::spawn_blocking` on dedicated blocking pool; upper-bounded concurrency via semaphore.
- TLS/key parsing and compression also offloaded if profiling indicates >100µs p99 per operation.

### 3.4 Transport Strategy
- Primary: QUIC (`quinn`) with stream-level flow control configured from CLI profile (dev/default/high-throughput).
- Fallback: WS over TLS (`tokio-tungstenite`) with identical control-plane semantics.
- Keepalive and liveness:
  - heartbeat interval jittered (to avoid herd synchronization)
  - missed-heartbeat budget with exponential backoff reconnect + max cap
- QUIC/WS parity is verified via behavioral conformance:
  - replayable command log harness.
  - transport-agnostic golden trace.
  - deterministic trace equivalence checks (`trace_quic == trace_ws`) for canonical scenarios.

### 3.5 Backpressure Contract (End-to-End)
At each boundary, define capacity + overflow behavior:
- inbound socket -> decode queue (bounded)
- decode -> routing queue (bounded)
- routing -> persistence queue (bounded)
- replay reads -> network sink windowed chunking

Persistence and replay semantics are explicit:
- `CommitPolicy { max_batch_items, max_batch_delay, fsync_mode }` is configured and benchmarked.
- replay pipeline uses sliding-window streaming with hard cap per request.
- replay honors client flow window and never accumulates unbounded chunk buffers.

Overload strategy is tiered and codified in ADR + code:
- control-plane: reject with explicit overload error
- data-plane: apply backpressure (window reduction / paced writes), avoid blind drop
- telemetry/logging: lossy with dropped-count metric
- introspection: degrade or drop introspection work before affecting transport
- replay: suspend producer and surface UI status `Backpressured`

### 3.6 Hard Resource Budget Contract
Global constraints are mandatory and config-validated:
- max concurrent sessions
- max concurrent streams per session
- max inflight frames per stream
- max total memory per node (soft + hard limits)
- max open file descriptors budget

Rules:
- actor/mailbox capacities must derive from the global budget model; no free-form per-actor overrides.
- configuration loading rejects invalid combinations (e.g., queue totals exceeding memory budget).
- runtime guardrail metrics continuously assert budget invariants.

### 3.7 Fairness and Starvation Control
Bounded queues alone are not sufficient; fairness is mandatory:
- per-session and per-tenant quotas on critical paths.
- token-bucket rate limiting per connection/session.
- scheduling policy prevents replay/introspection work from starving control-plane progress.
- avoid opportunistic work-stealing that can collapse fairness guarantees under burst load.
- starvation SLOs are measured (oldest queued age, per-tenant queue wait skew).

### 3.8 Runtime Isolation Pools
Execution pools are explicit and independently bounded:
- I/O runtime pool (Tokio async I/O).
- blocking/CPU pool (`spawn_blocking` + semaphore).
- introspection pool (semaphore-limited worker pool).
- plugin/policy pool (Phase 4, isolated from core runtime).

Each pool must expose:
- saturation metrics.
- queue depth / wait metrics.
- overload detection and degradation triggers.

### 3.9 Runtime Self-Protection Guard
Runtime enters deterministic degraded mode before collapse:
- triggers: sustained queue saturation, memory threshold breach, FD usage threshold breach.
- action: stop accepting new sessions, shed low-priority work, emit degraded mode status.
- objective: preserve existing active control/data-plane stability instead of crash-looping.

---

## 4. Data Model & Memory Layout Optimization

### 4.1 Type-System Hardening (Invalid States Unrepresentable)
Replace ad-hoc primitives with newtypes:
- `SessionId(u64)`
- `StreamId(NonZeroU64)`
- `AgentVersion(u16)`
- `AuthToken(Box<[u8]>)` (opaque bytes, avoids UTF-8 assumption)
- `Port(NonZeroU16)`

Use enums for protocol state machines:
- `ConnectionState::{Disconnected, Connecting, Handshaking, Active, Draining, Closed}`
- transition methods return `Result<NextState, StateTransitionError>`

For core session protocol flow, upgrade to typestate:
- `Session<Handshaking> -> Session<Active> -> Session<Draining>`
- invalid transitions are impossible at compile time (e.g., no `authenticate()` on `Session<Active>`).

### 4.2 Packet Representation
Avoid heap-heavy packet fields in hot path:
- prefer fixed-size fields for headers
- use borrowed views (`&[u8]`) / `Bytes` for payload segments
- parse-on-demand for debug/observability

For data-plane packet headers/metadata, `rkyv` is mandatory (with `bytecheck` validation and explicit versioning).
Control-plane config/auth payloads remain `serde_json` for compatibility and debuggability.
Versioning contract:
- schema version embedded in header.
- backward compatibility matrix documented and tested.
- explicit reject path for unsupported versions.
- migration/compatibility test suite gates release.

### 4.3 Layout + Cache Locality
- Prefer `Vec<T>` over `Vec<Box<T>>` for stream metadata.
- For high-frequency metrics/sample data, use SoA:
  - `Vec<StreamId>`
  - `Vec<Instant>`
  - `Vec<u32>` status codes
- Reorder struct fields by alignment to minimize padding.
- For multi-thread counters, use cacheline padding (`crossbeam_utils::CachePadded`) to avoid false sharing.

### 4.4 Copy Avoidance
- `Cow<'a, [u8]>` for payload fields that are usually borrowed but occasionally mutated.
- `Bytes`/`BytesMut` for network buffers with cheap clone semantics.
- `Arc<[u8]>` for immutable blobs shared across actors.
- Add explicit hot-path buffer pooling to reduce allocator churn:
  - default implementation: `sharded-slab`-backed pool for fixed-size pages (e.g., 4 KiB).
  - `Transport` actor acquires/reuses pooled buffers in read/write loops.
  - steady-state goal: near-zero fresh allocation in transport hot loops.

---

## 5. Error Taxonomy & Reliability Engineering

### 5.1 Domain Error Hierarchy
Do not use blanket `anyhow::Result` across boundaries. Define:
- `GripError` (top-level)
  - `Transport(TransportError)`
  - `Protocol(ProtocolError)`
  - `Auth(AuthError)`
  - `Storage(StorageError)`
  - `Backpressure(BackpressureError)`
  - `Resource(ResourceError)`
  - `Shutdown(ShutdownError)`

Implement with `thiserror`; preserve sources for observability.
Top-level/reporting errors should also implement `miette::Diagnostic` so CLI users get actionable help text, stable error codes, and remediation guidance.

### 5.2 Edge Case Matrix (Mandatory Behaviors)
- **Network partition:** bounded reconnect with jitter, resume streams if idempotent, otherwise fail-fast with explicit reason.
- **FD exhaustion (`EMFILE`):** stop accepting new sessions, emit critical alert, retry with cooldown, expose health degraded status.
- **Integer overflow:** use checked/saturating arithmetic by domain; compile with overflow checks in CI profiles.
- **Serialization bombs:** enforce max frame size + nesting depth + decode budget.
- **Thundering herd:** jittered timers, token-bucket retries, staged reconnect cohorts.

### 5.3 Graceful Shutdown Protocol
On SIGINT/SIGTERM:
1. set global `CancellationToken`
2. stop accepting new streams
3. drain in-flight control messages (deadline bounded)
4. flush persistence queue
5. send close frames / FIN best effort
6. force terminate after hard timeout with state snapshot

Shutdown outcome must be observable via structured final summary log.

---

## 6. Performance Toolchain & Operational Observability

### 6.1 Crate-Level Recommendations
- Locking: `parking_lot` for low-overhead uncontended locks.
- Hashing (non-adversarial internal maps): `ahash` for speed.
- JSON decode in hot observability path: evaluate `simd-json` behind feature flag; fallback to `serde_json` for portability.
- Channels: `tokio::mpsc` bounded for async ownership transfer; `crossbeam` for sync contexts.
- Diagnostics UX: `miette` + `thiserror` for actionable CLI/operator error output.
- CLI: `clap` with `derive` feature as the standard command/config interface.
- Serialization: `rkyv` + `bytecheck` for data-plane metadata, `serde_json` for control-plane payloads.
- Allocation strategy: `sharded-slab` for hot-path object/buffer pooling.
- Interactive terminal UX: `ratatui` for `grip status` and live tunnel views.
- Testing hardening: `bolero` frontend for `cargo-fuzz` + `kani` workflows.
- Async debug: `console-subscriber` and `tokio-console` for local actor/runtime diagnostics.

### 6.2 Instrumentation Requirements
- Tracing: `tracing` + `tracing-subscriber` with span fields (`session_id`, `stream_id`, `peer`).
- Metrics: `metrics` + exporter (Prometheus/OpenTelemetry).
- Metrics cardinality policy is enforced in code:
  - no dynamic labels from user input.
  - no raw user-controlled identifiers as labels.
  - approved label set wrapped by metrics helper macros/lints.
- Logging profile split:
  - production: structured JSON logs and trace layers only.
  - local/dev: human-readable pretty logs by default, optional `console-subscriber`.
- Every `tokio::spawn` task must be wrapped in an instrumented span with:
  - `task_name` (human-readable)
  - `parent_id` (if parent context exists)
- Structured logs only for production profile (no ad-hoc text logs).
- p50/p95/p99 latency histograms for:
  - stream open
  - frame decode
  - persistence commit
  - replay start-to-first-byte
- Latency attribution histograms are mandatory for root-cause analysis:
  - queue wait time
  - handler processing time
  - transport I/O wait
  - persistence wait
  - reconnect/backoff wait
- Mailbox saturation guardrail:
  - if queue depth > 90% capacity for longer than configured threshold, emit warning + degradation signal.
- Introspection isolation budget is enforced:
  - max %CPU budget
  - max memory budget
  - max concurrent introspection tasks

### 6.3 Benchmark + Test Mandates
- Criterion benchmarks for framing and routing hot paths.
- Property-based tests (`proptest`) for:
  - state machine transitions
  - protocol round-trip invariants
  - backpressure behavior under burst load
- Fuzzing (`cargo-fuzz`) for packet parser + archived payload validation.
- Scenario/property fuzz suites through `bolero`; model-check critical protocol invariants with `kani` where practical.
- Deterministic chaos mode behind feature flag:
  - delay injection
  - packet drop/reset injection
  - slow persistence simulation
  - reproducible via explicit seed

### 6.4 Structured Internal Event Log
In addition to logs/metrics, maintain compact internal ring buffer for deterministic postmortem:
- actor lifecycle transitions
- session/state transitions
- transport connect/disconnect/error events
- shutdown summary markers

Requirements:
- bounded memory ring buffer.
- snapshot export on fatal/degraded transitions.
- stable event schema versioned with compatibility notes.

---

## 7. Security & Unsafe Code Policy

### 7.1 DoS Surface Reduction
- No unbounded channels.
- No unbounded hashmap growth (enforce LRU/TTL caps for caches).
- Input size limits at transport and protocol layers.
- Timeouts on handshake, auth, reflection probes, and replay operations.

### 7.2 Unsafe Usage Rule
Unsafe is allowed only when a measured bottleneck justifies it.
Every `unsafe` block requires:
- a `// SAFETY:` comment describing invariants
- proof of invariant establishment adjacent to code
- tests that would fail if invariants are violated

### 7.3 Crypto/Auth Handling
- Zeroize token material after use where practical.
- Opaque token type; avoid accidental logging via `Debug` redaction wrapper.
- Constant-time comparison for secret material when applicable.

### 7.4 Compile-Time Feature Hardening
Define explicit feature profiles and enforce production safety:
- `production`: lean instrumentation, no debug-only hooks.
- `debug`: developer diagnostics (`console-subscriber`, extra assertions).
- `chaos`: deterministic fault injection.
- `introspection`: reflection/decode visibility path.

Rules:
- production build forbids debug-only code paths.
- `console-subscriber` and heavy debug instrumentation are disabled in production.
- CI validates feature matrix and rejects invalid combinations.

### 7.5 Hot-Path Code Audit Rule
Hot-path modules are explicitly tagged (transport read/write, frame parse, routing, persistence commit).
For tagged modules:
- no allocation without documented justification.
- no string formatting/logging in tight loops.
- no mutex on critical path.
- no hidden blocking calls.

Enforcement:
- CONTRIBUTING guidance + reviewer checklist.
- benchmark regression gates on hot-path changes.

---

## 8. Architecture Governance Process
Add explicit process artifacts to preserve constraints under team growth:
- `docs/adr/` holds Architecture Decision Records for major choices (actor model, rkyv, redb, overload tiering, isolation model).
- `RED_LINES.md` at repo root defines non-negotiable runtime rules and PR checklist.
- every major architecture change must include ADR update + red-line compliance check.

## 9. Revised Implementation Plan

### Phase 0 — OSS MVP (Weeks 0-3)
- Ship core end-user workflow: edge startup, CLI auth, `http/tcp` tunnel creation, and live status.
- Implement minimal control API (tunnel create/list/delete) and token validation.
- Deliver deterministic public endpoint routing behavior and single-node self-host deployment docs.
- Standardize CLI with `clap` derive, `miette` diagnostics, and a basic `ratatui` live status panel.
- Introduce architecture process baseline: `docs/adr/` + `RED_LINES.md` + PR checklist integration.
- Establish feature-profile scaffolding (`production`, `debug`, `chaos`, `introspection`) with safe defaults.

**Exit criteria:** a new user can self-host and expose a local service in <15 minutes with documented steps.

### Phase 1 — Correctness Kernel (Weeks 4-7)
- Define core types/newtypes + state machine enums.
- Upgrade session/auth core flow to typestate transitions.
- Implement error hierarchy with exhaustive mapping.
- Build actor skeleton with bounded channels, shared `Actor` trait, and cancellation.
- Ship deterministic graceful shutdown.
- Enforce spawn instrumentation policy (`task_name`, `parent_id`) for all runtime tasks.
- Implement hard resource budget model and config validation for capacity derivation.
- Codify overload tiering ADR and supervision strategies.
- Add mailbox mode transitions (`Running -> Draining -> RejectingNew`) and saturation guardrails.
- Implement fairness controls (per-session quotas + token buckets) for control-plane stability.

**Exit criteria:** no panic paths in integration tests; bounded-memory soak run passes.

### Phase 2 — Transport + Persistence (Weeks 8-11)
- QUIC primary + WS fallback with identical control semantics.
- redb persistence actor with replay chunk streaming.
- Backpressure instrumentation and overload responses.
- Enforce pooled hot-path buffers (`sharded-slab`) and mandatory `rkyv` metadata layout on data-plane packets.
- Add behavioral parity harness with replayable command logs and deterministic golden trace comparison.
- Define and benchmark `CommitPolicy { max_batch_items, max_batch_delay, fsync_mode }`.
- Enforce replay sliding-window hard caps and per-request replay length limits.
- Add `rkyv` compatibility matrix and unsupported-version reject/migration tests.

**Exit criteria:** stable under induced packet loss + reconnect storm test.

### Phase 3 — Introspection + Observability (Weeks 12-15)
- Reflection and protocol-aware decode pipeline.
- Structured tracing + metrics dashboards.
- Property tests and fuzz harness integrated in CI (`bolero` + `cargo-fuzz`), with `tokio-console` support for local async debugging.
- Enforce metrics cardinality policy via code wrappers/lints and explicit label allowlist.
- Add latency budget attribution histograms (queue wait, processing, I/O, persistence wait, backoff wait).
- Enforce introspection isolation budgets (CPU, memory, concurrency).
- Ship deterministic chaos mode and structured internal event ring buffer for postmortem replay.

**Exit criteria:** p99 latency and memory budget targets met in load tests.

### Phase 4 — Perfect OSS Alternative (Target-State)
- Multi-tenant governance (scoped credentials, RBAC, auditability) and migration compatibility profile.
- Multi-region reliability model with tested failover runbooks.
- Automated SLO/security readiness gates with bounded introspection overhead.
- Publish explicit multi-region consistency contract (strong vs eventual vs non-replicated domains).
- Enforce plugin/policy process isolation with IPC + CPU/memory quotas + killable sandbox.
- Require idempotency keys + dedup for all mutating control-plane APIs.

**Exit criteria:** platform demonstrates production-grade operability while preserving OSS portability and bounded-resource guarantees.

---

## 10. Production Readiness Gates
Before GA, all must pass:
- Soak test (24h) with packet loss, disconnect churn, and replay load.
- Resource chaos tests (`EMFILE`, low-memory pressure, disk latency injection).
- Shutdown integrity test (no data-loss beyond explicitly lossy telemetry path).
- Security review for DoS vectors + unsafe blocks.
- Task instrumentation audit: every spawned async task reports `task_name` + `parent_id` span metadata.
- Deterministic chaos campaign with fixed seed reproducing failure scenarios.
- Runtime self-protection guard test: system sheds load and enters degraded mode instead of collapse.
- Red-line policy compliance audit (`RED_LINES.md`) for GA candidate.

If any gate fails, launch is blocked.

## 11. Final Position
Grip should not be “a tunnel that usually works.” It must be a deterministic transport substrate with explicit failure semantics, bounded resource usage, and Rust-enforced invariants. If it cannot prove behavior under stress, it is not production-ready.

--------------------
File: plan/phase-00-oss-mvp.md
# Phase 00 — OSS MVP (Better-than-Baseline ngrok Alternative)

## Executive intent
- Ship a practical, self-hostable tunnel product that works end-to-end for developers in under 15 minutes.
- Prioritize user outcomes first: stable public endpoint, reliable reconnects, clear CLI UX, and safe-by-default auth.
- Constrain scope so the project can be used in real workflows before advanced platform hardening.

## Outcomes and success criteria
- A user can run `grip edge` + `grip http 3000` and receive a working public URL.
- Public ingress routes HTTP traffic to local services with deterministic host/path routing behavior.
- Agent reconnect behavior is bounded and user-visible (status + terminal errors).
- Auth tokens can be created, rotated, and revoked; unauthorized tunnel creation is blocked.
- Basic operator observability exists: structured logs, health endpoint, queue/backpressure counters.
- One-click local deployment path exists (Docker Compose) with documented environment variables.
- User-facing failures are actionable: error codes + help text replace raw OS/runtime error dumps.
- Repository governance baseline is in place (`docs/adr/` + `RED_LINES.md`) to prevent architectural drift.

### Definition of Done
- [ ] CLI supports `login`, `http`, `tcp`, `status`, and `logout` commands.
- [ ] Edge exposes minimal control API for tunnel lifecycle (`create/list/delete`) and token validation.
- [ ] Endpoint strategy documented: default wildcard domain + custom domain path.
- [ ] TLS strategy documented and runnable in dev/staging (self-signed or proxy-terminated).
- [ ] Quickstart and troubleshooting docs validated by a clean-machine test.
- [ ] CLI argument parsing is implemented with `clap` derive and profile-aware defaults.
- [ ] User-facing runtime errors use `miette::Diagnostic` with remediation guidance.
- [ ] `grip status` includes a live `ratatui` view (requests/sec, recent requests, tunnel p99 latency).
- [ ] Feature profile scaffolding exists (`production`, `debug`, `chaos`, `introspection`) with safe defaults.
- [ ] `RED_LINES.md` is published and enforced in PR checklist.

## Scope
### In scope
- MVP user journey (install -> authenticate -> start tunnel -> inspect status -> revoke).
- Control-plane API and tunnel lifecycle primitives.
- Public endpoint routing behavior for HTTP and TCP.
- Self-host deployment baseline (single-node) and operator runbook.

### Out of scope
- Full semantic parity with proprietary ngrok features.
- Advanced replay, deep introspection, and production SLO automation.
- Multi-region failover and enterprise policy controls.

## Architecture and implementation notes
- Keep existing correctness constraints (bounded queues, no panic paths, explicit backpressure).
- Use a thin product surface over Phase 01/02 internals:
  - CLI surface: ergonomic defaults and actionable errors.
  - Control API: stable versioned endpoints and ownership checks.
  - Ingress router: host/path mapping + deterministic fallback responses.
- CLI standards:
  - `clap` derive for commands/flags/env wiring.
  - `miette` diagnostics for all command failures (`code`, `help`, and chained source).
- Status UX:
  - keep plain output mode for scripting, add `ratatui` live mode for operators.
  - live mode minimum widgets: requests/sec sparkline, last 5 requests, tunnel latency p99.
- Runtime instrumentation rule applies in MVP:
  - all spawned async tasks include tracing span fields `task_name` and `parent_id` (when applicable).
- Governance baseline:
  - bootstrap ADR structure so architectural decisions are recorded before scale.
  - enforce red-line rules from day one to avoid “temporary exceptions” becoming permanent.
- Favor simplicity in persistence for MVP:
  - durable token and tunnel metadata,
  - bounded in-memory active session table,
  - defer advanced replay indexing until adoption requires it.

## Work breakdown (issue-sized)
### Product + Engineering
- [ ] Define MVP command UX and help text conventions.
- [ ] Implement control API v1 for tunnel lifecycle and token validation.
- [ ] Implement ingress route resolution (host/path/tcp) and offline tunnel behavior.
- [ ] Add endpoint policy module (naming rules, collision behavior, ownership).
- [ ] Add dev deployment artifacts (Dockerfile + compose + sample env).
- [ ] Wire CLI parser with `clap` derive and command-specific config validation.
- [ ] Introduce MVP error taxonomy implementing `miette::Diagnostic` for operator-facing commands.
- [ ] Implement `ratatui` live status dashboard with fallback non-interactive output mode.
- [ ] Add span instrumentation wrapper for all `tokio::spawn` callsites with `task_name` and `parent_id`.
- [ ] Create `docs/adr/` structure and initial ADR index for core architecture choices.
- [ ] Add root `RED_LINES.md` and CI/PR checklist hook for red-line enforcement.
- [ ] Add feature profile wiring (`production`, `debug`, `chaos`, `introspection`) with validation.

### Testing & Quality
- [ ] E2E quickstart test: create tunnel and verify public-to-local HTTP flow.
- [ ] Auth tests for invalid token, revoked token, and expired token behavior.
- [ ] Reconnect storm smoke test with bounded retry assertions.
- [ ] API contract tests for lifecycle endpoints.
- [ ] CLI snapshot tests for `miette` output (error code + help text present).
- [ ] Status UX tests for TUI widget rendering and non-TUI fallback behavior.
- [ ] Telemetry test ensuring spawned task spans include required metadata fields.
- [ ] CI check verifies `RED_LINES.md` checklist gate is present for PR review templates/workflow.

### Documentation
- [ ] Add one-minute quickstart.
- [ ] Add self-host deployment guide.
- [ ] Add troubleshooting matrix (DNS/TLS/auth/connectivity).
- [ ] Document feature profiles and intended runtime behavior per profile.
- [ ] Publish ADR authoring guide and update policy.

## Dependencies
- **Internal dependencies**
  - Uses Phase 01/02 runtime primitives as they become available, while preserving MVP fallback simplicity.
- **External dependencies**
  - `clap` (`derive`) for CLI shape and validation.
  - `miette` + `thiserror` for actionable user/operator diagnostics.
  - `ratatui` for live status dashboard mode.
  - `tracing` + `tracing-subscriber` for mandatory task-span instrumentation.

## Open questions
- Should custom domains be in MVP or immediate post-MVP?
- Is auto-upgrade path needed for agent binaries at MVP?
- Which compatibility affordances matter most to migrating ngrok users (CLI flags, API shape, webhook/dev tooling)?
- Should `ratatui` live view be default for `status`, or opt-in via `--live`?

--------------------
File: plan/phase-01-correctness-kernel-expanded.md
# Phase 01 — Correctness Kernel (Expanded)

> Source: phase-01-correctness-kernel.md
> Last expanded: 2026-02-13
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
- Connection/session lifecycle transitions are enforced via typestate for core protocol flow, with enum-backed state maps only where typestate is impractical.
- Top-level `GripError` and sub-error enums are wired across control-plane boundaries with source preservation.
- Actor skeleton components (`ConnSupervisor`, `StreamRegistry`, `PersistenceWorker`, `IntrospectionWorker`) communicate via bounded channels only.
- Global resource budget contract is defined and actor capacities are derived (not hand-tuned ad hoc).
- Actor supervision strategy is explicit per worker (`Fatal`, `RestartWithBackoff`, `Escalate`).
- Graceful shutdown integration tests pass without panic and with deterministic ordering.
- Bounded-memory soak run demonstrates no unbounded queue growth and no panic paths.

### Definition of Done
- [ ] No `.unwrap()`/`.expect()` remains in production runtime paths for phase-owned modules.
- [ ] All actor inboxes and internal work queues have explicit capacities and overflow behavior.
- [ ] Actor runtime uses one shared `Actor` trait (`inbox_capacity`, `handle`, `on_shutdown`, `run`) across control-plane workers.
- [ ] Mailbox mode transitions are explicit (`Running -> Draining -> RejectingNew -> Stopped`).
- [ ] Shutdown flow is driven by a shared cancellation primitive and deadline-enforced drain logic.
- [ ] Integration tests cover normal shutdown and forced-timeout shutdown.
- [ ] CI for touched crates runs `rustfmt` and `clippy` and fails on warnings where practical.
- [ ] All `tokio::spawn` callsites are instrumented with tracing fields `task_name` and `parent_id` (if parent exists).
- [ ] Config loader rejects invalid resource-budget combinations.
- [ ] Mailbox saturation guardrail emits warning/degrade signal when sustained >90% capacity.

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
  - If not already present, isolate core domain in a low-dependency crate/module (e.g., `core`/`domain`) used by transport and persistence layers.
  - Keep actor orchestration in a runtime crate/module (e.g., `runtime`), avoiding circular dependencies.
- **API boundaries and types**
  - Define strong IDs using tuple newtypes and `NonZero*` primitives where indicated.
  - Define explicit actor command enums per worker (e.g., `StreamRegistryCmd`) with typed response channels for query paths.
  - Introduce a shared `Actor` trait in runtime crate to standardize bounded inbox configuration and lifecycle behavior.
  - Use typestate for core session flow; compile-time invalid state transitions are preferred over runtime checks.
  - Encode actor supervision policy (`SupervisionStrategy`) in actor registration/wiring.
  - Add explicit actor runtime mode enum (`Running`, `Draining`, `RejectingNew`, `Stopped`).
- **Error strategy**
  - Use `thiserror` for `GripError` + subsystem enums; reserve `anyhow` for binary edge only (if used at all).
  - For operator-facing errors, implement `miette::Diagnostic` with stable codes and remediation hints.
  - Attach context at subsystem boundaries and preserve source errors for traceability.
- **Async strategy**
  - Use Tokio task-per-actor model with bounded `tokio::mpsc`.
  - For any CPU-heavy transforms discovered in this phase, gate `spawn_blocking` with semaphore limits.
  - Standardize cancellation with `tokio_util::sync::CancellationToken`.
  - Every spawned task must attach tracing span metadata: `task_name` and `parent_id` (when applicable).
  - Define isolation pools contract now: I/O runtime, blocking pool, introspection pool (placeholder), plugin/policy pool (placeholder).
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
  - Emit mailbox saturation metrics and warnings when capacity utilization stays above threshold.
- **Security basics**
  - Ensure token-like types avoid accidental plaintext `Debug`; add redaction wrappers where needed.

## Work breakdown (issue-sized)
### Engineering
- [ ] Define core newtypes and invariants — compilable domain module (backend engineer) — include constructors/`TryFrom` validation.
- [ ] Implement typestate session flow and supporting state transition API — transition-checked model (backend engineer) — invalid transitions are compile-time or typed runtime errors.
- [ ] Introduce `GripError` taxonomy and subsystem mapping — error modules wired at boundaries (backend engineer) — preserve `source` chains.
- [ ] Build shared runtime `Actor` trait and skeleton for four control-plane workers — runnable runtime graph (backend engineer) — bounded channels required.
- [ ] Implement explicit backpressure mapping on channel overflow — deterministic overload responses (backend engineer) — no silent drops on control-plane.
- [ ] Implement graceful shutdown coordinator — ordered drain + hard timeout fallback (backend engineer) — produce final summary event.
- [ ] Define global resource budget contract — central budget model + derived capacities (backend engineer).
- [ ] Implement actor supervision strategy wiring — per-actor `Fatal/RestartWithBackoff/Escalate` behavior (backend engineer).
- [ ] Implement actor mailbox mode transitions — `Running/Draining/RejectingNew/Stopped` with deterministic rejections (backend engineer).
- [ ] Add overload tiering ADR implementation scaffold — class-based overload behavior routing (backend engineer).
- [ ] Implement fairness hooks — per-session token bucket and quota checks in control-plane ingress (backend engineer).
- [ ] Implement runtime isolation pool scaffolding — I/O, blocking, introspection, plugin/policy pool contracts + saturation metrics (backend engineer).
- [ ] Implement budget invariant metrics/assertions — runtime checks for sessions/streams/memory/fd ceilings (backend engineer).
- [ ] Add operator-facing diagnostic metadata on domain/runtime errors — `miette` codes/help for CLI/reporting surfaces (backend engineer).
- [ ] Add spawn wrapper/macro enforcing tracing fields (`task_name`, `parent_id`) on all runtime task creation (backend engineer).

### Testing & Quality
- [ ] Add state-machine unit tests — transition matrix assertions (test engineer) — include illegal transition cases.
- [ ] Add actor overflow tests — bounded-channel overflow behaviors verified (test engineer) — ensure policy matches spec.
- [ ] Add shutdown integration tests — clean drain and forced-timeout paths (test engineer) — assert no panics and expected logs/events.
- [ ] Add bounded-memory soak harness (short-run in CI, long-run in nightly) — queue growth checks (test engineer) — fail on unbounded growth.
- [ ] Add compile-time and runtime tests for typestate guarantees (test engineer) — no invalid transition API available on wrong state types.
- [ ] Add instrumentation coverage test for task span metadata (test engineer) — fail if `task_name`/`parent_id` is missing.
- [ ] Add config-validation tests for resource budget math and invalid-capacity rejection (test engineer).
- [ ] Add supervision policy tests for fatal/restart/escalate paths (test engineer).
- [ ] Add starvation/fairness tests where one noisy session cannot block others (test engineer).
- [ ] Add sustained-high-queue tests verifying >90% saturation guardrail behavior (test engineer).
- [ ] Add pool-saturation tests validating detection and overload signaling across isolation pools (test engineer).

### DevOps / Delivery
- [ ] Enforce formatting and lint gates — CI jobs for `cargo fmt --check` and `cargo clippy` (platform engineer) — deny warnings for phase-owned crates if feasible.
- [ ] Add overflow-check CI profile — overflow checks enabled in CI test profile (platform engineer).
- [ ] Add test artifacts capture for shutdown traces — retained logs/traces for failures (platform engineer).
- [ ] Add local async-debug profile wiring — `console-subscriber` config and runbook for Phase 01 actor debugging (platform engineer).

### Documentation
- [ ] Document actor ownership model and queue capacity table — `docs/` architecture note (tech lead) — include overflow strategy per boundary.
- [ ] Publish overload tiering ADR (control-plane/data-plane/telemetry/introspection/replay) (tech lead).
- [ ] Publish global resource budget contract and derivation formulas (tech lead).
- [ ] Publish supervision policy ADR and crash/restart escalation semantics (tech lead).
- [ ] Document lock hierarchy policy — explicit ordering and "no lock across await" rule (tech lead).
- [ ] Document shutdown state diagram — operator runbook section (tech lead).

## Dependencies
- **Internal dependencies**
  - None upstream; this phase is foundational for all later phases.
- **External dependencies**
  - Rust crates: `thiserror`, `miette`, `tokio`, `tokio-util`, `tracing`, `console-subscriber` (debug profile), `governor` (or equivalent token-bucket), optionally `bytes`.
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
- Q: Should typestate cover all connection lifecycle stages immediately, or only auth/session-critical transitions first?
  - Default assumption if unanswered: implement typestate for auth/session-critical path first, then expand incrementally.
- Q: What saturation threshold and duration should trigger guardrail degradation?
  - Default assumption if unanswered: warning at >90% for 30s sustained, degrade at >95% for 60s sustained.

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
- Standardize actor lifecycle with one shared trait so backpressure and shutdown semantics cannot diverge by implementation.

## 2) Outcomes and success criteria
### Acceptance criteria
- All boundary APIs use strong newtypes (`SessionId`, `StreamId`, `Port`) and reject invalid values at construction time.
- Typestate protects auth/session-critical transitions, with state tables/tests covering remaining runtime transitions.
- `GripError` exposes stable top-level variants; each subsystem maps into it while preserving `source`.
- All four core actors run with explicit bounded inbox capacity and documented overflow policy per command category.
- Shutdown run emits final summary event with drain counts, timed-out components, and elapsed milliseconds.
- Soak run (minimum 30 minutes) shows stable queue depth ceilings and no panic/abort paths.
- All spawned async tasks emit spans containing `task_name` and `parent_id` (when parent exists).

### Definition of Done
- [ ] `cargo clippy --all-targets --all-features -- -D warnings` passes for phase-owned crates.
- [ ] `cargo test --all-targets` passes including shutdown and overflow integration tests.
- [ ] No `.unwrap()` / `.expect()` in production code under runtime/domain modules.
- [ ] Queue capacity table exists and is linked from docs and config defaults.
- [ ] Shutdown contract is documented with normal/forced timeout behavior and operator-facing logs.
- [ ] Error taxonomy document maps each public error code to trigger condition and remediation hint.
- [ ] Shared runtime `Actor` trait is used by all control-plane workers.
- [ ] Operator-facing error surfaces implement `miette::Diagnostic`.
- [ ] Spawn instrumentation checks enforce `task_name` + `parent_id` fields.

## 3) Scope control
### In scope
- Domain invariants via newtypes and conversion APIs.
- Connection lifecycle finite-state machine and legal transition enforcement.
- Typestate for core session/auth flow.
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
  - `pub trait Actor { type Message; type Context; fn inbox_capacity() -> usize; async fn handle(...); async fn on_shutdown(...); async fn run(...); }`
  - `pub struct Session<State> { id: SessionId, state: State }`
- Error handling:
  - `thiserror` enums at module boundaries; avoid opaque boxed errors internally.
  - Implement `miette::Diagnostic` for operator-facing errors with code/help metadata.
  - Map subsystem errors at boundary adapters; keep domain errors pure and deterministic.
- Async model:
  - Tokio task-per-actor with bounded `mpsc`; no unbounded channels.
  - Deadlines via `tokio::time::timeout`; cancellation via `CancellationToken`.
  - Backpressure strategy: reject new commands with typed overload error once queue is full.
  - Wrap all `tokio::spawn` callsites with instrumentation carrying `task_name` and `parent_id`.
- Observability:
  - `tracing::instrument` on actor handlers and shutdown stages.
  - Counters: `actor_inbox_overflow_total`, `shutdown_timeout_total`; gauges: `actor_inbox_depth`.
  - `console-subscriber` enabled in debug profile for actor queue/task diagnostics (`tokio-console`).
- Security basics:
  - Redact token-bearing fields with wrapper types implementing redacted `Debug`.

## 5) Work breakdown into tickets
### Engineering
- [ ] Ticket: Define ID newtypes and validation constructors — Deliverable: `domain::id` module with `TryFrom` and serde support — Verify: unit tests reject invalid zero/out-of-range values.
- [ ] Ticket: Implement connection FSM transition API — Deliverable: transition function/table and illegal transition errors — Verify: transition matrix tests for all state/event pairs.
- [ ] Ticket: Introduce typed error hierarchy — Deliverable: `GripError` + subsystem enums with `source` propagation — Verify: integration test asserts top-level error mapping for representative failures.
- [ ] Ticket: Implement actor skeleton graph — Deliverable: runnable supervisor that starts/stops four workers — Verify: integration test asserts startup order and graceful termination.
- [ ] Ticket: Define shared `Actor` trait contract — Deliverable: one runtime actor lifecycle API — Verify: all core workers compile against the trait.
- [ ] Ticket: Add bounded queue/backpressure policy — Deliverable: queue capacities in config + overflow mappings — Verify: overload tests assert deterministic error code per actor.
- [ ] Ticket: Build shutdown coordinator — Deliverable: cancellation fanout + deadline-bounded drain + summary event — Verify: normal and forced timeout integration tests.
- [ ] Ticket: Implement typestate session transitions — Deliverable: `Session<Handshaking|Active|Draining>` API — Verify: compile-fail/usage tests for invalid transitions.
- [ ] Ticket: Add `miette` diagnostics to operator-facing errors — Deliverable: code/help enriched error reporting — Verify: snapshot tests on representative failures.
- [ ] Ticket: Enforce spawn instrumentation wrapper — Deliverable: shared helper for `task_name` + `parent_id` spans — Verify: tracing integration test fails on missing fields.

### Testing & Quality
- [ ] Ticket: Add property tests for ID/state invariants — Deliverable: `proptest` suite (if already present) or deterministic table tests — Verify: repeatable CI run with fixed seed.
- [ ] Ticket: Add actor overflow tests — Deliverable: harness that fills inboxes to capacity — Verify: no panic, explicit overflow errors, stable memory.
- [ ] Ticket: Add shutdown race tests — Deliverable: tests covering in-flight commands during shutdown — Verify: no deadlocks and expected cancellation outcomes.
- [ ] Ticket: Add short soak test profile — Deliverable: CI-compatible bounded-memory soak target — Verify: queue depth plateau and no growth trend.
- [ ] Ticket: Add typestate API tests — Deliverable: compile-time guard coverage for invalid transitions — Verify: negative compile tests or doctest compile-fail checks.
- [ ] Ticket: Add task-span metadata checks — Deliverable: trace assertions for `task_name`/`parent_id` — Verify: failing test on missing metadata.

### DevOps / Delivery
- [ ] Ticket: Enforce Rust house gates — Deliverable: CI jobs for fmt, clippy `-D warnings`, test — Verify: failing lint blocks merge.
- [ ] Ticket: Capture failing test artifacts — Deliverable: shutdown/overflow trace artifacts attached in CI — Verify: artifact links appear on failed runs.
- [ ] Ticket: Add profile-specific capacity config — Deliverable: dev/default/high-throughput capacity presets — Verify: config smoke tests load each profile.
- [ ] Ticket: Add async-debug profile tooling — Deliverable: `console-subscriber` wiring and runbook — Verify: engineers can inspect actor runtime with `tokio-console`.

### Docs / Developer Experience
- [ ] Ticket: Author actor ownership ADR — Deliverable: architecture doc with ownership and lock rules — Verify: reviewed and linked from phase index.
- [ ] Ticket: Publish queue capacity table — Deliverable: per-actor capacity + overflow behavior matrix — Verify: operator runbook includes table.
- [ ] Ticket: Document shutdown runbook — Deliverable: step-by-step operator actions for graceful/forced stop — Verify: dry-run performed in staging.

## 6) Dependencies
- On earlier phases: none; this is the base.
- External dependencies: `tokio`, `tokio-util`, `thiserror`, `miette`, `tracing`, `console-subscriber` (debug profile), optional `bytes`; CI support for soak profile.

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
- Q: Do we enforce typestate across the entire connection lifecycle now or stage it?
  - Default assumption if unanswered: enforce typestate for auth/session-critical path now, expand incrementally later.

## 11) Hand-off notes to next phase
- Defer transport wire-level implementation and handshake specifics to Phase 02.
- Preserve stable actor command/event contracts for transport adapter integration.
- Do not break `GripError` top-level variants; next phases may only add scoped sub-variants.

--------------------
File: plan/phase-01-correctness-kernel.md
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
- [ ] No `.unwrap()`/`.expect()` remains in production runtime paths for phase-owned modules.
- [ ] All actor inboxes and internal work queues have explicit capacities and overflow behavior.
- [ ] Actor runtime uses one shared `Actor` trait (`inbox_capacity`, `handle`, `on_shutdown`, `run`) across control-plane workers.
- [ ] Mailbox mode transitions are explicit (`Running -> Draining -> RejectingNew -> Stopped`).
- [ ] Shutdown flow is driven by a shared cancellation primitive and deadline-enforced drain logic.
- [ ] Integration tests cover normal shutdown and forced-timeout shutdown.
- [ ] CI for touched crates runs `rustfmt` and `clippy` and fails on warnings where practical.
- [ ] All `tokio::spawn` callsites are instrumented with tracing fields `task_name` and `parent_id` (if parent exists).
- [ ] Config loader rejects invalid resource-budget combinations.
- [ ] Mailbox saturation guardrail emits warning/degrade signal when sustained >90% capacity.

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
  - If not already present, isolate core domain in a low-dependency crate/module (e.g., `core`/`domain`) used by transport and persistence layers.
  - Keep actor orchestration in a runtime crate/module (e.g., `runtime`), avoiding circular dependencies.
- **API boundaries and types**
  - Define strong IDs using tuple newtypes and `NonZero*` primitives where indicated.
  - Define explicit actor command enums per worker (e.g., `StreamRegistryCmd`) with typed response channels for query paths.
  - Introduce a shared `Actor` trait in runtime crate to standardize bounded inbox configuration and lifecycle behavior.
  - Use typestate for core session flow; compile-time invalid state transitions are preferred over runtime checks.
  - Encode actor supervision policy (`SupervisionStrategy`) in actor registration/wiring.
  - Add explicit actor runtime mode enum (`Running`, `Draining`, `RejectingNew`, `Stopped`).
- **Error strategy**
  - Use `thiserror` for `GripError` + subsystem enums; reserve `anyhow` for binary edge only (if used at all).
  - For operator-facing errors, implement `miette::Diagnostic` with stable codes and remediation hints.
  - Attach context at subsystem boundaries and preserve source errors for traceability.
- **Async strategy**
  - Use Tokio task-per-actor model with bounded `tokio::mpsc`.
  - For any CPU-heavy transforms discovered in this phase, gate `spawn_blocking` with semaphore limits.
  - Standardize cancellation with `tokio_util::sync::CancellationToken`.
  - Every spawned task must attach tracing span metadata: `task_name` and `parent_id` (when applicable).
  - Define isolation pools contract now: I/O runtime, blocking pool, introspection pool (placeholder), plugin/policy pool (placeholder).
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
  - Emit mailbox saturation metrics and warnings when capacity utilization stays above threshold.
- **Security basics**
  - Ensure token-like types avoid accidental plaintext `Debug`; add redaction wrappers where needed.

## Work breakdown (issue-sized)
### Engineering
- [ ] Define core newtypes and invariants — compilable domain module (backend engineer) — include constructors/`TryFrom` validation.
- [ ] Implement typestate session flow and supporting state transition API — transition-checked model (backend engineer) — invalid transitions are compile-time or typed runtime errors.
- [ ] Introduce `GripError` taxonomy and subsystem mapping — error modules wired at boundaries (backend engineer) — preserve `source` chains.
- [ ] Build shared runtime `Actor` trait and skeleton for four control-plane workers — runnable runtime graph (backend engineer) — bounded channels required.
- [ ] Implement explicit backpressure mapping on channel overflow — deterministic overload responses (backend engineer) — no silent drops on control-plane.
- [ ] Implement graceful shutdown coordinator — ordered drain + hard timeout fallback (backend engineer) — produce final summary event.
- [ ] Define global resource budget contract — central budget model + derived capacities (backend engineer).
- [ ] Implement actor supervision strategy wiring — per-actor `Fatal/RestartWithBackoff/Escalate` behavior (backend engineer).
- [ ] Implement actor mailbox mode transitions — `Running/Draining/RejectingNew/Stopped` with deterministic rejections (backend engineer).
- [ ] Add overload tiering ADR implementation scaffold — class-based overload behavior routing (backend engineer).
- [ ] Implement fairness hooks — per-session token bucket and quota checks in control-plane ingress (backend engineer).
- [ ] Implement runtime isolation pool scaffolding — I/O, blocking, introspection, plugin/policy pool contracts + saturation metrics (backend engineer).
- [ ] Implement budget invariant metrics/assertions — runtime checks for sessions/streams/memory/fd ceilings (backend engineer).
- [ ] Add operator-facing diagnostic metadata on domain/runtime errors — `miette` codes/help for CLI/reporting surfaces (backend engineer).
- [ ] Add spawn wrapper/macro enforcing tracing fields (`task_name`, `parent_id`) on all runtime task creation (backend engineer).

### Testing & Quality
- [ ] Add state-machine unit tests — transition matrix assertions (test engineer) — include illegal transition cases.
- [ ] Add actor overflow tests — bounded-channel overflow behaviors verified (test engineer) — ensure policy matches spec.
- [ ] Add shutdown integration tests — clean drain and forced-timeout paths (test engineer) — assert no panics and expected logs/events.
- [ ] Add bounded-memory soak harness (short-run in CI, long-run in nightly) — queue growth checks (test engineer) — fail on unbounded growth.
- [ ] Add compile-time and runtime tests for typestate guarantees (test engineer) — no invalid transition API available on wrong state types.
- [ ] Add instrumentation coverage test for task span metadata (test engineer) — fail if `task_name`/`parent_id` is missing.
- [ ] Add config-validation tests for resource budget math and invalid-capacity rejection (test engineer).
- [ ] Add supervision policy tests for fatal/restart/escalate paths (test engineer).
- [ ] Add starvation/fairness tests where one noisy session cannot block others (test engineer).
- [ ] Add sustained-high-queue tests verifying >90% saturation guardrail behavior (test engineer).
- [ ] Add pool-saturation tests validating detection and overload signaling across isolation pools (test engineer).

### DevOps / Delivery
- [ ] Enforce formatting and lint gates — CI jobs for `cargo fmt --check` and `cargo clippy` (platform engineer) — deny warnings for phase-owned crates if feasible.
- [ ] Add overflow-check CI profile — overflow checks enabled in CI test profile (platform engineer).
- [ ] Add test artifacts capture for shutdown traces — retained logs/traces for failures (platform engineer).
- [ ] Add local async-debug profile wiring — `console-subscriber` config and runbook for Phase 01 actor debugging (platform engineer).

### Documentation
- [ ] Document actor ownership model and queue capacity table — `docs/` architecture note (tech lead) — include overflow strategy per boundary.
- [ ] Publish overload tiering ADR (control-plane/data-plane/telemetry/introspection/replay) (tech lead).
- [ ] Publish global resource budget contract and derivation formulas (tech lead).
- [ ] Publish supervision policy ADR and crash/restart escalation semantics (tech lead).
- [ ] Document lock hierarchy policy — explicit ordering and "no lock across await" rule (tech lead).
- [ ] Document shutdown state diagram — operator runbook section (tech lead).

## Dependencies
- **Internal dependencies**
  - None upstream; this phase is foundational for all later phases.
- **External dependencies**
  - Rust crates: `thiserror`, `miette`, `tokio`, `tokio-util`, `tracing`, `console-subscriber` (debug profile), `governor` (or equivalent token-bucket), optionally `bytes`.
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
- Q: Should typestate cover all connection lifecycle stages immediately, or only auth/session-critical transitions first?
  - Default assumption if unanswered: implement typestate for auth/session-critical path first, then expand incrementally.
- Q: What saturation threshold and duration should trigger guardrail degradation?
  - Default assumption if unanswered: warning at >90% for 30s sustained, degrade at >95% for 60s sustained.

## Notes for future phases
- Defer full transport protocol implementation details to Phase 02.
- Defer persistence schema tuning and replay performance work to Phase 02.
- Defer full reflection/decode and observability dashboard work to Phase 03.

--------------------
File: plan/phase-02-transport-persistence-expanded.md
# Phase 02 — Transport + Persistence (Expanded)

> Source: phase-02-transport-persistence.md
> Last expanded: 2026-02-13
> Intent: This document expands the original phase with execution details. It does not change scope.

## 0) Original phase (verbatim)
```markdown
# Phase 02 — Transport + Persistence

## Executive intent
- Deliver resilient transport functionality with QUIC as primary and WebSocket-over-TLS fallback while preserving identical control-plane semantics.
- Implement persistence/replay mechanics with explicit ownership and bounded pipelines.
- Enforce end-to-end backpressure behavior at ingress, routing, persistence, and replay boundaries.
- Validate operational stability under packet loss and reconnect storm conditions.

## Outcomes and success criteria
- QUIC and WS transports pass a shared control-plane conformance suite.
- QUIC and WS behavioral traces are deterministically equivalent for canonical command logs.
- Reconnect behavior uses jittered backoff with bounded retries and clear terminal error states.
- Persistence actor writes and replay chunk streaming function under bounded memory constraints.
- Backpressure metrics and overload responses are emitted and observable for each queue boundary.
- Induced packet-loss and reconnect-storm tests meet stability targets from plan exit criteria.
- Transport hot loops use pooled buffers with stable allocation profile under reconnect/load churn.
- Data-plane header/metadata serialization uses `rkyv` + `bytecheck` with explicit versioning.
- Persistence batching semantics are explicit (`max_batch_items`, `max_batch_delay`, `fsync_mode`) and benchmarked.
- Replay path enforces sliding-window and max replay-length caps per request.

### Definition of Done
- [ ] QUIC primary path is production-usable with configurable flow-control profiles.
- [ ] WS fallback path supports equivalent control semantics and error mapping.
- [ ] Persistence/replay path uses bounded queues and deterministic overflow handling.
- [ ] Replay start-to-first-byte and persistence commit latency metrics are emitted.
- [ ] Fault-injection tests for packet loss and reconnect storms pass.
- [ ] Buffer pool is integrated in transport read/write loops (`sharded-slab` or equivalent fixed-page pool).
- [ ] Data-plane packet metadata path is `rkyv`-encoded and validated before access.
- [ ] Behavioral conformance suite includes replayable command log + golden-trace comparison across QUIC/WS.
- [ ] `CommitPolicy` is implemented and benchmarked against p95/p99 commit latency targets.
- [ ] Replay stream obeys hard cap + client window with no unbounded chunk accumulation.

## Scope
### In scope
- QUIC transport implementation and operational configuration.
- WS fallback implementation with parity semantics.
- Persistence actor integration and replay chunk streaming.
- Backpressure contract implementation and instrumentation.

### Out of scope
- Deep reflection metadata and protocol-aware introspection UX.
- Full fuzz/property testing integration in CI (Phase 03 focus).
- Advanced dashboard polish and SLO reporting automation.

## Architecture and Rust implementation notes
- **Crate/workspace boundaries**
  - Keep transport adapters isolated behind a shared trait boundary to enforce semantic parity.
  - Persistence implementation remains owned by a dedicated actor module to avoid cross-cutting locks.
- **API boundaries and types**
  - Normalize transport events into a common internal enum (e.g., `TransportEvent`) before routing.
  - Keep replay interfaces stream-oriented (chunk iterators/async streams) to avoid large in-memory buffers.
  - Preserve Phase 01 typestate guarantees in handshake/session transitions; avoid regressing to permissive runtime-only checks.
  - Add transport-agnostic trace event schema for parity verification (`trace_quic == trace_ws` checks).
- **Error strategy**
  - Map QUIC/WS-specific failures into `TransportError` variants with recoverable vs terminal classification.
  - Persist layer failures map into `StorageError`, surfaced with context to callers.
- **Async strategy**
  - Tokio for network I/O.
  - Bounded semaphore around reconnect attempts and CPU-heavy serialization/deserialization if needed.
  - Enforce handshake/auth timeouts and per-operation deadlines.
  - Every spawned transport/persistence task includes tracing span fields `task_name` and `parent_id` (when available).
- **Persistence approach**
  - Use redb-owned write actor pattern with serialized writes and explicit backpressure.
  - Define schema ownership and migration discipline before broad feature expansion.
  - Define commit batching policy struct:
    - `max_batch_items`
    - `max_batch_delay`
    - `fsync_mode`
  - Apply backpressure once write queue crosses configured threshold rather than hidden latency growth.
- **Serialization**
  - Prefer `Bytes`/borrowed slices for frame payloads and chunked replay responses.
  - Mandate `rkyv` for data-plane headers/metadata and enforce `bytecheck` validation on decode.
  - Keep control-plane config/auth payloads on `serde_json` for compatibility/debuggability.
  - Embed schema version in data-plane headers; reject unsupported versions deterministically.
- **Allocation strategy**
  - Add reusable fixed-page buffer pooling on transport hot path (default: `sharded-slab`).
  - Avoid per-iteration `BytesMut::with_capacity` allocations in tight loops.
- **Replay memory discipline**
  - Sliding-window stream only; never stage full replay in memory.
  - Enforce max replay length per request and respect downstream client window.
- **Observability**
  - Trace spans around connect, handshake, stream-open, persist-commit, replay-read.
  - Metrics for reconnect attempts, backoff stage, queue depth, dropped telemetry, replay throughput.
  - Support `tokio-console` in debug profile for reconnect/task scheduling analysis during fault injection.
- **Security basics**
  - Enforce input/frame size limits and decode depth guards at transport ingress.
  - Keep token handling opaque and redact sensitive values in logs.

## Work breakdown (issue-sized)
### Engineering
- [ ] Implement QUIC transport adapter — operational connect/send/receive path (backend engineer) — include flow-control profile config.
- [ ] Implement WS fallback adapter — parity control-plane behavior (backend engineer) — align protocol semantics with QUIC path.
- [ ] Create shared transport conformance harness — protocol-semantic parity checks (backend engineer) — one suite, two adapters.
- [ ] Add deterministic trace parity layer — transport-agnostic event capture + golden trace compare (backend engineer).
- [ ] Add reconnect state machine policies — jittered exponential backoff with cap (backend engineer) — include partition handling.
- [ ] Implement persistence actor integration — write/read APIs and bounded queue contracts (backend engineer).
- [ ] Implement replay chunk streaming — windowed async streaming API (backend engineer) — backpressure-aware.
- [ ] Implement overload response mapping by boundary — explicit errors/status codes (backend engineer).
- [ ] Integrate transport buffer pool abstraction — fixed-page lease/reuse API in read/write loops (backend engineer).
- [ ] Implement `rkyv` schema for data-plane metadata — encode/decode + version gate (backend engineer).
- [ ] Implement persistence `CommitPolicy` — batch sizing, latency budget, fsync mode (backend engineer).
- [ ] Implement replay cap enforcement — max replay length + sliding-window enforcement (backend engineer).
- [ ] Add spawn instrumentation guard (wrapper/macro) to enforce `task_name` + `parent_id` spans (backend engineer).

### Testing & Quality
- [ ] Add integration tests for QUIC and WS handshake/auth timeout handling (test engineer).
- [ ] Add packet-loss simulation tests — transport resiliency assertions (test engineer).
- [ ] Add reconnect-storm tests — bounded retry + herd-avoidance behavior (test engineer).
- [ ] Add persistence crash-recovery and replay correctness tests (test engineer).
- [ ] Add memory-bound replay tests — ensure no unbounded buffering (test engineer).
- [ ] Add allocator-churn regression tests for reconnect/load storms — pooled buffer reuse expected (test engineer).
- [ ] Add `rkyv` compatibility/validation tests — corrupted/unsupported metadata is rejected deterministically (test engineer).
- [ ] Add deterministic golden-trace conformance tests — QUIC and WS traces must match for canonical logs (test engineer).
- [ ] Add commit-policy benchmarks/tests — verify throughput and commit p95/p99 against policy variants (test engineer).
- [ ] Add replay-cap tests — enforce max replay length and client-window adherence (test engineer).
- [ ] Add data-plane version migration tests — compatibility matrix and unsupported-version reject path (test engineer).
- [ ] Add seeded chaos tests for transport/persistence faults — deterministic delay/drop/reset/slow-storage scenarios (test engineer).

### DevOps / Delivery
- [ ] Add environment-configured transport profiles — dev/default/high-throughput (platform engineer).
- [ ] Add metrics exporter wiring for transport and persistence KPIs (platform engineer).
- [ ] Add chaos-test CI/nightly job hooks for packet loss and reconnect churn (platform engineer).
- [ ] Add debug profile for async runtime inspection — `console-subscriber` wiring for Phase 02 reliability work (platform engineer).
- [ ] Add deterministic chaos profile runner in CI/nightly with seed capture/replay (platform engineer).

### Documentation
- [ ] Document transport parity contract and protocol invariants (tech lead).
- [ ] Document golden-trace conformance method and accepted diff policy (tech lead).
- [ ] Document persistence queue capacities and overload policies (tech lead).
- [ ] Document `CommitPolicy` options and tuning guidance (tech lead).
- [ ] Document replay cap defaults and operational impact (tech lead).
- [ ] Write operator guidance for degraded mode (e.g., WS fallback active, EMFILE handling) (tech lead).

## Dependencies
- **Internal dependencies**
  - Phase 01 actor runtime, typed errors, and shutdown primitives must be in place.
- **External dependencies**
  - `quinn`, `tokio-tungstenite`, `redb`, `tokio`, `tracing`, `console-subscriber` (debug profile), `rkyv`, `bytecheck`, `sharded-slab`, metrics exporter stack.
  - Network test environment capable of packet loss/churn simulation.

## Risks and mitigations
- Risk: Semantic drift between QUIC and WS adapters.
  - Mitigation: Shared conformance test harness is required before merge.
- Risk: Persistence actor becomes throughput bottleneck.
  - Mitigation: Benchmark commit latency; tune batching and flush policy with bounded limits.
- Risk: Reconnect storms amplify load.
  - Mitigation: Jittered backoff, retry token buckets, and cohort-based reconnect gating.

## Test plan
- Unit tests: reconnect policy math, backoff caps, overflow mappings.
- Integration tests: transport adapter conformance, persistence actor correctness, replay chunk ordering.
- E2E / system tests: packet-loss and reconnect-storm scenarios with sustained stream activity.
- Non-functional tests (load, soak, security): replay throughput soak; oversized frame rejection; handshake timeout behavior.

## Rollout / migration plan (if applicable)
- Roll out QUIC path first in canary profile; keep WS fallback enabled.
- Enable persistence actor in staged environments with replay validation checks.
- Add runtime feature flags for fallback behavior and backpressure policy tuning.
- Rollback strategy: disable new adapters/paths via config and retain prior stable transport mode.

## Open questions
- Q: What replay retention duration and storage budget are required for GA?
  - Default assumption if unanswered: adopt conservative retention with explicit max size caps.
- Q: Should fallback to WS occur automatically on QUIC failure or require policy gate?
  - Default assumption if unanswered: automatic fallback with clear metric/log signal.
- Q: What are target thresholds for reconnect storm test pass/fail?
  - Default assumption if unanswered: no panic, bounded retries, stable queue depth, and successful recovery for idempotent streams.
- Q: What fixed-page buffer sizes/counts should be default per transport profile?
  - Default assumption if unanswered: start with 4 KiB pages and profile-based pool caps; tune via soak benchmarks.
- Q: Which `CommitPolicy` profile should be default for OSS deployment?
  - Default assumption if unanswered: moderate batch size with latency-first delay cap and safe fsync mode.

## Notes for future phases
- Defer full reflection/decode and protocol-introspection enrichment to Phase 03.
- Defer CI integration of fuzz/property suites to Phase 03 hardening.

```

## 1) Executive intent
- Deliver transport reliability with QUIC primary and WS fallback under one semantic contract.
- Keep persistence/replay operationally safe via bounded pipelines and explicit ownership.
- Enforce backpressure at every ingress and storage boundary so overload behavior is deterministic.
- Prove resilience with fault-injection tests before calling the phase done.
- Reduce tail-latency volatility in hot loops by explicitly pooling transport buffers.
- Lock in zero-copy metadata handling with mandatory validated `rkyv` on data-plane headers.

## 2) Outcomes and success criteria
### Acceptance criteria
- Shared conformance suite passes for both QUIC and WS adapters with identical control outcomes.
- Reconnect policy applies jittered exponential backoff, cap, and terminal states with emitted reason codes.
- Persistence write queue and replay pipeline remain bounded; no unbounded buffering in steady-state load tests.
- Metrics available for commit latency, replay first-byte latency, reconnect attempts, queue saturation, and overflow rejects.
- Packet-loss and reconnect-storm scenarios meet exit criteria: no panic, bounded retries, and successful recovery path.
- Transport steady-state runs show low allocator churn due to pooled fixed-page buffers.
- Data-plane metadata decode path validates archived payloads before access and rejects invalid versions deterministically.

### Definition of Done
- [ ] QUIC and WS adapters implement a shared `TransportAdapter` contract and pass conformance tests.
- [ ] Handshake/auth, read/write, and close semantics are consistent across adapters.
- [ ] Persistence actor uses explicit queue capacity and deterministic overflow policy.
- [ ] Replay streaming is chunked/windowed with explicit cancellation and timeout behavior.
- [ ] CI includes chaos/fault test jobs for transport loss and reconnect storms.
- [ ] Transport adapter loops use pooled buffer leases (no per-iteration fresh allocation in hot loop).
- [ ] `rkyv` + `bytecheck` is implemented for data-plane metadata schema with version gates.
- [ ] Spawn instrumentation contract (`task_name`, `parent_id`) is verified for transport/persistence tasks.

## 3) Scope control
### In scope
- QUIC and WS transport adapters with semantic parity.
- Reconnect policy and overload handling.
- Persistence actor integration and replay chunk streaming.
- Backpressure instrumentation and operational metrics.

### Out of scope
- Introspection/decode product features and dashboards.
- Full property/fuzz matrix integration beyond required coverage in this phase.
- Non-essential analytics tooling.

### Explicit non-goals
- Adding additional transport protocols.
- Broad persistence engine redesign.
- Optimizing for peak throughput before correctness/reliability thresholds are green.

## 4) Technical plan (Rust-first)
### Architecture decisions
- Define `TransportAdapter` trait and enforce parity through one shared test harness.
- Normalize adapter events into `TransportEvent` before routing to runtime actors.
- Keep persistence writes single-owner via actor to avoid lock contention and mixed transaction semantics.
- Replay path must be streaming-first (`Stream<Item = Result<Bytes, StorageError>>`) to avoid memory spikes.

### Rust implementation notes
- Module layout:
  - `transport::adapter`, `transport::quic`, `transport::ws`, `transport::conformance`
  - `persistence::actor`, `persistence::schema`, `persistence::replay`
- Type sketch:
  - `trait TransportAdapter { async fn connect(...); async fn send(...); async fn recv(...); }`
  - `enum TransportEvent { Connected, Frame(Bytes), Closed(CloseReason), Error(TransportError) }`
  - `enum ReconnectState { Idle, BackingOff{attempt:u32,until:Instant}, Exhausted }`
  - `struct BufferPool { /* sharded-slab backed fixed-page leases */ }`
- Error handling:
  - `TransportError` with `Recoverable` vs `Terminal` classification.
  - `StorageError` for commit/read/replay boundaries with durable context.
- Async model:
  - Timeouts for connect/handshake/send/receive/replay chunk operations.
  - Semaphore-limited reconnect attempts to avoid herd behavior.
  - Cancellation-aware replay streams to stop work immediately on client disconnect.
  - Spawned tasks must include tracing fields `task_name` and `parent_id` (if parent exists).
- Persistence/migrations:
  - Assumption: storage schema already exists from prior baseline.
  - Keep migrations additive; gate incompatible changes behind explicit migration step.
- Serialization and allocation:
  - Mandate `rkyv` + `bytecheck` for data-plane metadata payloads.
  - Keep control-plane payloads on `serde_json`.
  - Integrate `sharded-slab` or equivalent fixed-page pool for network buffer reuse.
- Observability:
  - Trace spans: `transport.connect`, `transport.handshake`, `persist.commit`, `replay.chunk`.
  - Metrics: reconnect counters, queue depth gauges, latency histograms, overflow rejects.
  - Debug profile includes `console-subscriber` for reconnect/task scheduling analysis (`tokio-console`).
- Security basics:
  - Enforce frame size limits and decode guardrails on ingress.
  - Redact credentials/tokens in transport logs.

## 5) Work breakdown into tickets
### Engineering
- [ ] Ticket: Implement `TransportAdapter` trait and shared event model — Deliverable: trait + adapter wiring — Verify: compiler-level parity and conformance harness compile.
- [ ] Ticket: Build QUIC adapter path — Deliverable: connect/send/recv/close with flow-control configs — Verify: adapter integration tests for handshake and stream lifecycle.
- [ ] Ticket: Build WS fallback adapter path — Deliverable: same semantic behavior as QUIC — Verify: conformance suite passes for WS.
- [ ] Ticket: Implement reconnect policy machine — Deliverable: jittered exponential backoff with max attempt cap — Verify: deterministic unit tests for backoff sequence and terminal state.
- [ ] Ticket: Integrate persistence write actor — Deliverable: bounded write queue and commit API — Verify: commit correctness and overflow behavior tests.
- [ ] Ticket: Implement replay chunk streaming — Deliverable: bounded, cancellable replay stream API — Verify: start-to-first-byte metrics and memory-bound integration tests.
- [ ] Ticket: Add overload response mapping — Deliverable: explicit error/status mapping per boundary — Verify: overload integration tests across ingress/persistence/replay.
- [ ] Ticket: Add transport buffer pool — Deliverable: fixed-page lease API in read/write loops — Verify: allocator churn regression benchmark stays within target.
- [ ] Ticket: Implement `rkyv` metadata schema — Deliverable: archived data-plane header encode/decode with versioning — Verify: compatibility + invalid payload rejection tests.
- [ ] Ticket: Enforce spawn instrumentation helper — Deliverable: shared runtime wrapper for task spans — Verify: trace tests assert `task_name` and `parent_id`.

### Testing & Quality
- [ ] Ticket: Conformance suite for adapter parity — Deliverable: single suite run against QUIC and WS — Verify: identical outcomes for canonical command traces.
- [ ] Ticket: Packet-loss chaos tests — Deliverable: deterministic loss scenarios (e.g., 1%, 5%, burst) — Verify: no panic and successful reconnect where expected.
- [ ] Ticket: Reconnect-storm tests — Deliverable: multi-client reconnect harness — Verify: bounded retry rates and stable queue depths.
- [ ] Ticket: Persistence crash-recovery tests — Deliverable: simulated process interruption tests — Verify: committed data durability and replay consistency.
- [ ] Ticket: Replay memory bounds tests — Deliverable: large-stream replay scenario — Verify: RSS remains within phase budget.
- [ ] Ticket: Buffer reuse soak test — Deliverable: long-run transport churn scenario — Verify: stable allocation rate and pool hit ratio above threshold.
- [ ] Ticket: `rkyv` validation fuzz tests — Deliverable: malformed archive corpus checks — Verify: deterministic rejection without panic.

### DevOps / Delivery
- [ ] Ticket: Add transport profile configs — Deliverable: dev/default/high-throughput settings — Verify: profile smoke tests and docs updates.
- [ ] Ticket: Wire transport/persistence metrics exporters — Deliverable: runtime metrics endpoint/dashboard feed — Verify: metrics visible in staging.
- [ ] Ticket: Add nightly chaos jobs — Deliverable: CI/nightly jobs for loss and reconnect churn — Verify: artifact retention with failure traces.
- [ ] Ticket: Add async-debug profile wiring — Deliverable: `console-subscriber` integration and runbook — Verify: Phase 02 engineers can inspect runtime behavior with `tokio-console`.

### Docs / Developer Experience
- [ ] Ticket: Write parity contract document — Deliverable: invariants and expected adapter behavior — Verify: referenced by conformance tests.
- [ ] Ticket: Publish persistence queue/backpressure table — Deliverable: capacity and overflow policy matrix — Verify: linked from runbook.
- [ ] Ticket: Operator degraded-mode runbook — Deliverable: WS fallback and EMFILE handling guidance — Verify: staged incident drill completed.

## 6) Dependencies
- On earlier phases: requires Phase 01 actor runtime, typed errors, and shutdown primitives.
- External dependencies: `quinn`, `tokio-tungstenite`, `redb`, `rkyv`, `bytecheck`, `sharded-slab`, `console-subscriber` (debug profile), Tokio runtime, and a packet-loss simulation environment.

## 7) Risks and mitigations
- Risk: semantic drift between QUIC and WS behavior.
  - Mitigation: block merge unless shared conformance suite passes both.
  - Early warning signal: adapter-specific conditional logic in command handling path.
- Risk: persistence actor saturates and becomes throughput bottleneck.
  - Mitigation: bounded batching with latency guardrails; benchmark commit p95/p99.
  - Early warning signal: sustained write queue depth near cap and rising commit latency.
- Risk: reconnect storms amplify system load.
  - Mitigation: jitter, token-bucket limits, and cohort staggering.
  - Early warning signal: synchronized reconnect attempts and repeated overload errors.

## 8) Test plan
- Unit: reconnect math, overflow mappings, retry classification.
- Integration: adapter conformance, persistence commit/replay behavior, timeout/cancellation.
- E2E: packet-loss and reconnect-storm scenarios under active streams.
- Performance/reliability: replay throughput soak and queue saturation recovery.
- Security: oversized frame rejection and credential redaction checks.

## 9) Rollout, migration, and rollback (if applicable)
- Rollout steps: enable QUIC in canary, keep WS fallback on, then increase traffic share.
- Migration/backfill: bring persistence actor online in staging first and validate replay parity with baseline data.
- Rollback strategy: config-gate new adapters and persistence path; fall back to prior stable mode without schema rollback where possible.

## 10) Open questions (and default assumptions)
- Q: What replay retention/storage budget is mandatory for GA?
  - Default assumption if unanswered: conservative retention with hard size cap and explicit eviction policy.
- Q: Should WS fallback be automatic or policy-gated?
  - Default assumption if unanswered: automatic fallback with observable metric/log marker.
- Q: What reconnect-storm pass thresholds are release-blocking?
  - Default assumption if unanswered: no panic, bounded retries, stable queue depth, and recovery for idempotent operations.
- Q: What default fixed-page buffer size/capacity should be used per transport profile?
  - Default assumption if unanswered: 4 KiB page with profile-specific pool cap tuned via soak benchmarks.

## 11) Hand-off notes to next phase
- Defer deep decode/introspection enrichment to Phase 03.
- Preserve transport event schema and persistence replay contract for observability instrumentation.
- Avoid breaking metric names introduced here; next phase should extend, not rename.

--------------------
File: plan/phase-02-transport-persistence.md
# Phase 02 — Transport + Persistence

## Executive intent
- Deliver resilient transport functionality with QUIC as primary and WebSocket-over-TLS fallback while preserving identical control-plane semantics.
- Implement persistence/replay mechanics with explicit ownership and bounded pipelines.
- Enforce end-to-end backpressure behavior at ingress, routing, persistence, and replay boundaries.
- Validate operational stability under packet loss and reconnect storm conditions.

## Outcomes and success criteria
- QUIC and WS transports pass a shared control-plane conformance suite.
- QUIC and WS behavioral traces are deterministically equivalent for canonical command logs.
- Reconnect behavior uses jittered backoff with bounded retries and clear terminal error states.
- Persistence actor writes and replay chunk streaming function under bounded memory constraints.
- Backpressure metrics and overload responses are emitted and observable for each queue boundary.
- Induced packet-loss and reconnect-storm tests meet stability targets from plan exit criteria.
- Transport hot loops use pooled buffers with stable allocation profile under reconnect/load churn.
- Data-plane header/metadata serialization uses `rkyv` + `bytecheck` with explicit versioning.
- Persistence batching semantics are explicit (`max_batch_items`, `max_batch_delay`, `fsync_mode`) and benchmarked.
- Replay path enforces sliding-window and max replay-length caps per request.

### Definition of Done
- [ ] QUIC primary path is production-usable with configurable flow-control profiles.
- [ ] WS fallback path supports equivalent control semantics and error mapping.
- [ ] Persistence/replay path uses bounded queues and deterministic overflow handling.
- [ ] Replay start-to-first-byte and persistence commit latency metrics are emitted.
- [ ] Fault-injection tests for packet loss and reconnect storms pass.
- [ ] Buffer pool is integrated in transport read/write loops (`sharded-slab` or equivalent fixed-page pool).
- [ ] Data-plane packet metadata path is `rkyv`-encoded and validated before access.
- [ ] Behavioral conformance suite includes replayable command log + golden-trace comparison across QUIC/WS.
- [ ] `CommitPolicy` is implemented and benchmarked against p95/p99 commit latency targets.
- [ ] Replay stream obeys hard cap + client window with no unbounded chunk accumulation.

## Scope
### In scope
- QUIC transport implementation and operational configuration.
- WS fallback implementation with parity semantics.
- Persistence actor integration and replay chunk streaming.
- Backpressure contract implementation and instrumentation.

### Out of scope
- Deep reflection metadata and protocol-aware introspection UX.
- Full fuzz/property testing integration in CI (Phase 03 focus).
- Advanced dashboard polish and SLO reporting automation.

## Architecture and Rust implementation notes
- **Crate/workspace boundaries**
  - Keep transport adapters isolated behind a shared trait boundary to enforce semantic parity.
  - Persistence implementation remains owned by a dedicated actor module to avoid cross-cutting locks.
- **API boundaries and types**
  - Normalize transport events into a common internal enum (e.g., `TransportEvent`) before routing.
  - Keep replay interfaces stream-oriented (chunk iterators/async streams) to avoid large in-memory buffers.
  - Preserve Phase 01 typestate guarantees in handshake/session transitions; avoid regressing to permissive runtime-only checks.
  - Add transport-agnostic trace event schema for parity verification (`trace_quic == trace_ws` checks).
- **Error strategy**
  - Map QUIC/WS-specific failures into `TransportError` variants with recoverable vs terminal classification.
  - Persist layer failures map into `StorageError`, surfaced with context to callers.
- **Async strategy**
  - Tokio for network I/O.
  - Bounded semaphore around reconnect attempts and CPU-heavy serialization/deserialization if needed.
  - Enforce handshake/auth timeouts and per-operation deadlines.
  - Every spawned transport/persistence task includes tracing span fields `task_name` and `parent_id` (when available).
- **Persistence approach**
  - Use redb-owned write actor pattern with serialized writes and explicit backpressure.
  - Define schema ownership and migration discipline before broad feature expansion.
  - Define commit batching policy struct:
    - `max_batch_items`
    - `max_batch_delay`
    - `fsync_mode`
  - Apply backpressure once write queue crosses configured threshold rather than hidden latency growth.
- **Serialization**
  - Prefer `Bytes`/borrowed slices for frame payloads and chunked replay responses.
  - Mandate `rkyv` for data-plane headers/metadata and enforce `bytecheck` validation on decode.
  - Keep control-plane config/auth payloads on `serde_json` for compatibility/debuggability.
  - Embed schema version in data-plane headers; reject unsupported versions deterministically.
- **Allocation strategy**
  - Add reusable fixed-page buffer pooling on transport hot path (default: `sharded-slab`).
  - Avoid per-iteration `BytesMut::with_capacity` allocations in tight loops.
- **Replay memory discipline**
  - Sliding-window stream only; never stage full replay in memory.
  - Enforce max replay length per request and respect downstream client window.
- **Observability**
  - Trace spans around connect, handshake, stream-open, persist-commit, replay-read.
  - Metrics for reconnect attempts, backoff stage, queue depth, dropped telemetry, replay throughput.
  - Support `tokio-console` in debug profile for reconnect/task scheduling analysis during fault injection.
- **Security basics**
  - Enforce input/frame size limits and decode depth guards at transport ingress.
  - Keep token handling opaque and redact sensitive values in logs.

## Work breakdown (issue-sized)
### Engineering
- [ ] Implement QUIC transport adapter — operational connect/send/receive path (backend engineer) — include flow-control profile config.
- [ ] Implement WS fallback adapter — parity control-plane behavior (backend engineer) — align protocol semantics with QUIC path.
- [ ] Create shared transport conformance harness — protocol-semantic parity checks (backend engineer) — one suite, two adapters.
- [ ] Add deterministic trace parity layer — transport-agnostic event capture + golden trace compare (backend engineer).
- [ ] Add reconnect state machine policies — jittered exponential backoff with cap (backend engineer) — include partition handling.
- [ ] Implement persistence actor integration — write/read APIs and bounded queue contracts (backend engineer).
- [ ] Implement replay chunk streaming — windowed async streaming API (backend engineer) — backpressure-aware.
- [ ] Implement overload response mapping by boundary — explicit errors/status codes (backend engineer).
- [ ] Integrate transport buffer pool abstraction — fixed-page lease/reuse API in read/write loops (backend engineer).
- [ ] Implement `rkyv` schema for data-plane metadata — encode/decode + version gate (backend engineer).
- [ ] Implement persistence `CommitPolicy` — batch sizing, latency budget, fsync mode (backend engineer).
- [ ] Implement replay cap enforcement — max replay length + sliding-window enforcement (backend engineer).
- [ ] Add spawn instrumentation guard (wrapper/macro) to enforce `task_name` + `parent_id` spans (backend engineer).

### Testing & Quality
- [ ] Add integration tests for QUIC and WS handshake/auth timeout handling (test engineer).
- [ ] Add packet-loss simulation tests — transport resiliency assertions (test engineer).
- [ ] Add reconnect-storm tests — bounded retry + herd-avoidance behavior (test engineer).
- [ ] Add persistence crash-recovery and replay correctness tests (test engineer).
- [ ] Add memory-bound replay tests — ensure no unbounded buffering (test engineer).
- [ ] Add allocator-churn regression tests for reconnect/load storms — pooled buffer reuse expected (test engineer).
- [ ] Add `rkyv` compatibility/validation tests — corrupted/unsupported metadata is rejected deterministically (test engineer).
- [ ] Add deterministic golden-trace conformance tests — QUIC and WS traces must match for canonical logs (test engineer).
- [ ] Add commit-policy benchmarks/tests — verify throughput and commit p95/p99 against policy variants (test engineer).
- [ ] Add replay-cap tests — enforce max replay length and client-window adherence (test engineer).
- [ ] Add data-plane version migration tests — compatibility matrix and unsupported-version reject path (test engineer).
- [ ] Add seeded chaos tests for transport/persistence faults — deterministic delay/drop/reset/slow-storage scenarios (test engineer).

### DevOps / Delivery
- [ ] Add environment-configured transport profiles — dev/default/high-throughput (platform engineer).
- [ ] Add metrics exporter wiring for transport and persistence KPIs (platform engineer).
- [ ] Add chaos-test CI/nightly job hooks for packet loss and reconnect churn (platform engineer).
- [ ] Add debug profile for async runtime inspection — `console-subscriber` wiring for Phase 02 reliability work (platform engineer).
- [ ] Add deterministic chaos profile runner in CI/nightly with seed capture/replay (platform engineer).

### Documentation
- [ ] Document transport parity contract and protocol invariants (tech lead).
- [ ] Document golden-trace conformance method and accepted diff policy (tech lead).
- [ ] Document persistence queue capacities and overload policies (tech lead).
- [ ] Document `CommitPolicy` options and tuning guidance (tech lead).
- [ ] Document replay cap defaults and operational impact (tech lead).
- [ ] Write operator guidance for degraded mode (e.g., WS fallback active, EMFILE handling) (tech lead).

## Dependencies
- **Internal dependencies**
  - Phase 01 actor runtime, typed errors, and shutdown primitives must be in place.
- **External dependencies**
  - `quinn`, `tokio-tungstenite`, `redb`, `tokio`, `tracing`, `console-subscriber` (debug profile), `rkyv`, `bytecheck`, `sharded-slab`, metrics exporter stack.
  - Network test environment capable of packet loss/churn simulation.

## Risks and mitigations
- Risk: Semantic drift between QUIC and WS adapters.
  - Mitigation: Shared conformance test harness is required before merge.
- Risk: Persistence actor becomes throughput bottleneck.
  - Mitigation: Benchmark commit latency; tune batching and flush policy with bounded limits.
- Risk: Reconnect storms amplify load.
  - Mitigation: Jittered backoff, retry token buckets, and cohort-based reconnect gating.

## Test plan
- Unit tests: reconnect policy math, backoff caps, overflow mappings.
- Integration tests: transport adapter conformance, persistence actor correctness, replay chunk ordering.
- E2E / system tests: packet-loss and reconnect-storm scenarios with sustained stream activity.
- Non-functional tests (load, soak, security): replay throughput soak; oversized frame rejection; handshake timeout behavior.

## Rollout / migration plan (if applicable)
- Roll out QUIC path first in canary profile; keep WS fallback enabled.
- Enable persistence actor in staged environments with replay validation checks.
- Add runtime feature flags for fallback behavior and backpressure policy tuning.
- Rollback strategy: disable new adapters/paths via config and retain prior stable transport mode.

## Open questions
- Q: What replay retention duration and storage budget are required for GA?
  - Default assumption if unanswered: adopt conservative retention with explicit max size caps.
- Q: Should fallback to WS occur automatically on QUIC failure or require policy gate?
  - Default assumption if unanswered: automatic fallback with clear metric/log signal.
- Q: What are target thresholds for reconnect storm test pass/fail?
  - Default assumption if unanswered: no panic, bounded retries, stable queue depth, and successful recovery for idempotent streams.
- Q: What fixed-page buffer sizes/counts should be default per transport profile?
  - Default assumption if unanswered: start with 4 KiB pages and profile-based pool caps; tune via soak benchmarks.
- Q: Which `CommitPolicy` profile should be default for OSS deployment?
  - Default assumption if unanswered: moderate batch size with latency-first delay cap and safe fsync mode.

## Notes for future phases
- Defer full reflection/decode and protocol-introspection enrichment to Phase 03.
- Defer CI integration of fuzz/property suites to Phase 03 hardening.

--------------------
File: plan/phase-03-introspection-observability-expanded.md
# Phase 03 — Introspection + Observability (Expanded)

> Source: phase-03-introspection-observability.md
> Last expanded: 2026-02-13
> Intent: This document expands the original phase with execution details. It does not change scope.

## 0) Original phase (verbatim)
```markdown
# Phase 03 — Introspection + Observability

## Executive intent
- Deliver protocol-aware introspection and decode visibility that supports debugging and operations without destabilizing hot paths.
- Establish production-grade observability with structured traces, metrics, and latency distributions.
- Integrate property testing and fuzzing into CI to harden protocol/state correctness guarantees.
- Validate p99 latency and memory budgets under representative load before production readiness gates.

## Outcomes and success criteria
- Reflection and protocol-aware decode pipeline is operational with bounded resource usage.
- Tracing and metrics are emitted with stable schemas and key dimensions (`session_id`, `stream_id`, peer).
- Dashboards/alerts expose p50/p95/p99 for stream open, frame decode, persistence commit, replay first byte.
- Property-based tests and fuzz harnesses run in CI/nightly with actionable failure artifacts.
- Load tests demonstrate conformance with p99 latency and memory budget targets.
- Production profile emits structured JSON logs while local profile retains human-readable pretty logs.
- Async task traces are complete: each spawned task carries `task_name` and `parent_id` (when parent exists).
- Metrics cardinality is policy-enforced in code (no user-controlled dynamic labels).
- Latency budget attribution is available (queue wait, processing, I/O, persistence wait, backoff wait).
- Introspection execution remains inside explicit CPU/memory/concurrency budgets.
- Runtime self-protection guard transitions system to degraded mode under sustained saturation/memory/fd pressure.

### Definition of Done
- [ ] Introspection worker path is bounded, timeout-protected, and failure-isolated.
- [ ] Structured JSON logs and distributed tracing are enabled in production profile.
- [ ] Metrics coverage includes queue depths, drop counts, retries, and latency histograms.
- [ ] `proptest` suites and parser fuzz targets are integrated into automated pipelines.
- [ ] Budget gate reports are generated and reviewed for release decision.
- [ ] Local/dev tracing profile supports pretty output and `tokio-console` for actor/runtime debugging.
- [ ] `bolero` scenarios are integrated for stateful/property fuzz workflows.
- [ ] Metrics emission uses allowlisted labels via wrapper/macro linting.
- [ ] Structured internal event ring buffer is implemented and exported on degraded/fatal transitions.
- [ ] Deterministic chaos mode (seeded) is available for observability stress validation.
- [ ] Runtime self-protection guard is implemented and validated in overload scenarios.

## Scope
### In scope
- Reflection and decode pipeline implementation details.
- Tracing/metrics/logging instrumentation and dashboards.
- Property tests and fuzzing integration.
- Performance validation against latency and memory goals.

### Out of scope
- New transport protocol additions beyond QUIC/WS.
- Major data model redesign not required by observability/introspection goals.
- Post-GA product analytics features unrelated to operational telemetry.

## Architecture and Rust implementation notes
- **Crate/workspace boundaries**
  - Keep introspection logic in a dedicated module/worker to preserve isolation and avoid coupling to transport hot paths.
  - Keep observability contracts (metric names/labels, log schemas) centralized to avoid drift.
- **API boundaries and types**
  - Define typed decode outcomes (`DecodedFrame`, `DecodeErrorClass`) rather than opaque maps.
  - Keep reflection cache interfaces explicit about TTL, size limits, and invalidation triggers.
- **Error strategy**
  - Classify decode/introspection failures as non-fatal where possible; surface degraded status explicitly.
  - Preserve failure context for triage while preventing secret leakage.
- **Async strategy**
  - Enforce timeouts for reflection probes and decode tasks.
  - Use bounded concurrency for CPU-heavy decode/transforms; avoid unbounded fan-out.
- **Serialization**
  - Validate archived payload access when using zero-copy formats; reject invalid payloads deterministically.
  - Maintain backward-compatibility/versioning notes for telemetry payload changes.
- **Observability**
  - `tracing` spans around I/O and decode boundaries.
  - Use `tracing-subscriber` layer split: JSON in production, pretty logs in local/dev.
  - Enable `console-subscriber` in local/dev debug profile for async task/latency/channel insight.
  - Require spawned task spans to include `task_name` + `parent_id` fields.
  - Metrics histograms/counters/gauges aligned with SLO reporting.
  - Enforce metrics label allowlist wrappers to prevent cardinality blowups.
  - Add latency decomposition histograms: queue wait, processing, I/O wait, persistence wait, backoff wait.
  - Maintain bounded internal event ring buffer for deterministic postmortem.
  - Structured logs in JSON with redacted sensitive fields.
- **Isolation budgets**
  - Enforce introspection budget via semaphores + resource guards:
    - max concurrent introspection tasks
    - max memory budget for introspection buffers/cache
    - max CPU utilization share for introspection workers
- **Security basics**
  - Enforce decode/frame limits to prevent parser/resource abuse.
  - Ensure no secret-bearing payloads leak via logs, traces, or metrics labels.

## Work breakdown (issue-sized)
### Engineering
- [ ] Implement reflection cache and lookup workflow — bounded cache with TTL/cap policy (backend engineer).
- [ ] Implement protocol-aware decode pipeline — typed decode artifacts and error classes (backend engineer).
- [ ] Add timeout/cancellation wrappers around introspection/decode operations (backend engineer).
- [ ] Instrument tracing spans at transport, decode, persistence, and replay boundaries (backend engineer).
- [ ] Add metrics emission for latency histograms and queue/drop counters (backend engineer).
- [ ] Create observability schema module — canonical metric/log field definitions (backend engineer).
- [ ] Add subscriber profile wiring — production JSON vs local pretty + optional console layer (backend engineer).
- [ ] Enforce spawn instrumentation contract in shared runtime helpers (`task_name`, `parent_id`) (backend engineer).
- [ ] Implement metrics label policy wrappers/macros — allowlist enforcement and dynamic-label blocking (backend engineer).
- [ ] Implement latency attribution metrics pipeline — queue/process/I-O/persistence/backoff histograms (backend engineer).
- [ ] Implement introspection budget guards — cpu/memory/concurrency enforcement in worker runtime (backend engineer).
- [ ] Implement structured internal event ring buffer — bounded event log with export on failure/degrade (backend engineer).
- [ ] Add deterministic chaos mode hooks — seeded delay/drop/reset/slow-storage injection points (backend engineer).
- [ ] Implement runtime self-protection controller — threshold monitoring + degraded mode transition logic (backend engineer).

### Testing & Quality
- [ ] Add `proptest` suites for state transitions and protocol round-trip invariants (test engineer).
- [ ] Add fuzz targets for packet parsing and archived payload validation (test engineer).
- [ ] Add decode pipeline integration tests with malformed/oversized inputs (test engineer).
- [ ] Add load test scenarios for p99 latency + memory budget verification (test engineer).
- [ ] Add regression tests ensuring introspection failure does not crash data-plane flow (test engineer).
- [ ] Add `bolero` model/scenario tests for protocol and state-machine invariants (test engineer).
- [ ] Add tracing profile integration tests (prod JSON and local pretty/console) (test engineer).
- [ ] Add metric cardinality policy tests — dynamic/user labels must be rejected at compile/runtime policy boundary (test engineer).
- [ ] Add latency attribution integrity tests — end-to-end checks for decomposition histogram emission (test engineer).
- [ ] Add introspection budget enforcement tests — workload cannot exceed configured cpu/memory/concurrency ceilings (test engineer).
- [ ] Add seeded chaos reproducibility tests — same seed produces same injected-fault timeline (test engineer).
- [ ] Add internal event-log correctness tests — ring buffer ordering, bounds, and export behavior (test engineer).
- [ ] Add runtime self-protection tests — overload triggers admission control + degraded signaling before collapse (test engineer).

### DevOps / Delivery
- [ ] Integrate `proptest` and fuzz jobs (CI/nightly split) with artifact retention (platform engineer).
- [ ] Deploy dashboards and alert rules for key latencies and degradation signals (platform engineer).
- [ ] Add release gate automation that evaluates latency/memory thresholds (platform engineer).
- [ ] Add local debug profile docs/tooling for `tokio-console` attachment (platform engineer).
- [ ] Add chaos profile execution pipeline (seeded) in nightly reliability jobs (platform engineer).
- [ ] Add runtime self-protection dashboards/alerts (queue saturation, memory, fd thresholds) (platform engineer).

### Documentation
- [ ] Document telemetry schema and cardinality rules (tech lead).
- [ ] Document metrics label policy and forbidden-label classes (tech lead).
- [ ] Document latency attribution model and p99 triage workflow (tech lead).
- [ ] Publish runbook for interpreting degraded introspection states (tech lead).
- [ ] Publish deterministic chaos usage guide (seed management + replay workflow) (tech lead).
- [ ] Publish runtime self-protection runbook (thresholds, actions, recovery procedures) (tech lead).
- [ ] Document fuzz/property-test ownership and triage process (tech lead).

## Dependencies
- **Internal dependencies**
  - Requires completed Phase 01 foundations and Phase 02 transport/persistence behavior.
- **External dependencies**
  - `tracing`, `tracing-subscriber`, `console-subscriber`, `metrics` + exporter, `proptest`, `bolero`, `cargo-fuzz` toolchain.
  - Load-test environment with representative traffic and controllable resource constraints.

## Risks and mitigations
- Risk: Observability overhead increases latency on hot path.
  - Mitigation: sample strategically, benchmark instrumentation overhead, keep expensive formatting off hot path.
- Risk: Metrics label cardinality explosion.
  - Mitigation: enforce schema guidelines, deny dynamic labels, and gate emission through allowlist wrappers.
- Risk: Fuzz/proptest instability causes CI noise.
  - Mitigation: deterministic seeds for CI smoke runs; longer randomized runs in nightly pipeline.

## Test plan
- Unit tests: reflection cache eviction/TTL behavior; decode error classification.
- Integration tests: decode pipeline with valid/invalid frames; observability emission correctness.
- E2E / system tests: load scenarios collecting latency histograms and memory curves.
- Non-functional tests (load, soak, security): fuzzing, parser abuse tests, long-running soak with observability enabled.

## Rollout / migration plan (if applicable)
- Introduce observability schema versioning to avoid dashboard breakage.
- Stage introspection features behind feature flags until performance budgets pass.
- Roll forward with canary thresholds; rollback by disabling introspection-heavy features while preserving core transport.

## Open questions
- Q: What exact p99 latency and memory budget thresholds are release-blocking?
  - Default assumption if unanswered: use thresholds defined in production readiness gate policy document.
- Q: Which fuzz targets are mandatory in CI versus nightly due to runtime cost?
  - Default assumption if unanswered: parser smoke fuzz in CI, extended corpus/nightly fuzz runs.
- Q: What level of dashboard/alert completeness is required before GA sign-off?
  - Default assumption if unanswered: all four mandated latency histograms plus degradation/error-rate alerts.
- Q: Should `tokio-console` be enabled automatically in `dev` profile or only behind an explicit flag?
  - Default assumption if unanswered: enabled in dedicated debug profile, opt-in for normal dev runs.
- Q: What exact introspection isolation budget defaults should ship for OSS profile (CPU%, MB, concurrency)?
  - Default assumption if unanswered: conservative defaults with explicit override and alerting.

## Notes for future phases
- Defer post-GA optimizations (e.g., selective unsafe micro-optimizations) until profiling proves bottlenecks.
- Defer non-operational analytics enhancements to product roadmap after production hardening.

```

## 1) Executive intent
- Add introspection and decode visibility that helps operations without destabilizing the data path.
- Standardize telemetry schemas so metrics, traces, and logs are consistent and operationally actionable.
- Raise assurance with property tests and fuzzing integrated into delivery pipelines.
- Enforce release readiness using measurable latency and memory budgets.
- Close the local-vs-production observability gap with explicit subscriber profiles and async runtime debugging support.

## 2) Outcomes and success criteria
### Acceptance criteria
- Introspection/decode worker is isolated, bounded, timeout-protected, and non-fatal to core transport flow.
- Telemetry emits stable dimensions and schema (`session_id`, `stream_id`, peer) with no high-cardinality leakage.
- Dashboards show p50/p95/p99 for stream open, decode, persistence commit, replay first byte.
- `proptest` and fuzz jobs run automatically (CI/nightly split) with reproducible artifacts on failure.
- Representative load tests meet release gate budgets for p99 latency and memory.
- Production runs JSON-structured telemetry while local/dev runs pretty logs with optional runtime console.
- Spawned task traces include `task_name` and `parent_id` consistently across services.

### Definition of Done
- [ ] Introspection path has queue/concurrency/timeouts with deterministic overload/failure behavior.
- [ ] Structured logs are JSON and include correlation fields while redacting sensitive data.
- [ ] Metrics/tracing schema is versioned and documented.
- [ ] Property tests and fuzz targets are wired into CI/nightly with ownership and triage process.
- [ ] Release gate report is generated and reviewed by engineering + ops.
- [ ] `tracing-subscriber` profile split is implemented (prod JSON, local pretty).
- [ ] `console-subscriber`/`tokio-console` is available for local actor/task debugging.
- [ ] `bolero` scenarios cover stateful protocol/property fuzz paths.

## 3) Scope control
### In scope
- Reflection/decode pipeline and isolation model.
- Observability instrumentation and schema governance.
- Property and fuzz test hardening workflows.
- Performance validation and release gate automation.

### Out of scope
- New transport protocols.
- Product analytics unrelated to operational telemetry.
- Broad data model redesign not required by introspection/observability goals.

### Explicit non-goals
- Chasing dashboard aesthetics before telemetry correctness.
- Turning introspection into a hard dependency for successful stream processing.
- Adding unsafe optimizations unless profiling proves necessity.

## 4) Technical plan (Rust-first)
### Architecture decisions
- Keep introspection as a dedicated worker with bounded resources and explicit failure isolation.
- Centralize observability schema in one module to prevent metric/log naming drift.
- Treat decode failures as classified outcomes, not fatal process errors unless corruption/security limits are exceeded.
- Separate CI smoke checks from longer nightly fuzz/property runs for deterministic signal quality.

### Rust implementation notes
- Module layout:
  - `introspection::worker`, `introspection::decode`, `introspection::cache`
  - `observability::schema`, `observability::metrics`, `observability::tracing`
- Type sketch:
  - `enum DecodedFrame { ... }`
  - `enum DecodeErrorClass { Malformed, UnsupportedVersion, LimitExceeded, Internal }`
  - `struct ReflectionEntry { key: FrameType, value: Metadata, expires_at: Instant }`
- Error handling:
  - `IntrospectionError` classified into recoverable/non-fatal vs fatal.
  - Preserve source context and request identifiers; never leak secrets.
- Async model:
  - Timeout all reflection probes/decode tasks.
  - Use semaphore-limited worker pool for CPU-heavy decode.
  - Ensure cancellation token propagation through decode pipeline.
  - Require task spawn instrumentation with `task_name` and `parent_id` fields.
- Data/persistence:
  - Assumption: telemetry storage/export pipeline exists from prior phases.
  - Schema changes are additive and version-tagged.
- API/versioning:
  - Version metric/log schema and provide deprecation window for renamed fields.
- Observability:
  - Spans around ingest/decode/persist/replay boundaries.
  - Histograms for latency, counters for errors/retries/drops, gauges for queue depth.
  - Subscriber profile split by environment: production JSON, local pretty, debug console optional.
- Security:
  - Strict frame/decode limits to prevent resource abuse.
  - Redaction wrappers for potentially sensitive payload fields.

## 5) Work breakdown into tickets
### Engineering
- [ ] Ticket: Implement reflection cache with TTL/cap — Deliverable: bounded cache module with eviction policy — Verify: deterministic eviction/expiry tests.
- [ ] Ticket: Build typed decode pipeline — Deliverable: `DecodedFrame` + `DecodeErrorClass` flow — Verify: integration tests for valid/malformed/oversized frames.
- [ ] Ticket: Add timeout/cancellation guards — Deliverable: bounded introspection execution path — Verify: timeout behavior tests and cancellation propagation checks.
- [ ] Ticket: Instrument tracing across critical boundaries — Deliverable: span coverage on transport/decode/persistence/replay — Verify: trace integration test asserts expected span fields.
- [ ] Ticket: Implement metrics schema and emitters — Deliverable: centralized metric definitions + exporters — Verify: metric snapshot tests and staging dashboard validation.
- [ ] Ticket: Version observability schema — Deliverable: schema version field + migration notes — Verify: compatibility tests for old/new dashboards.
- [ ] Ticket: Add env-aware tracing subscriber stack — Deliverable: prod JSON/local pretty/debug console profiles — Verify: integration tests assert expected format/layers.
- [ ] Ticket: Enforce spawn span contract — Deliverable: runtime helper that injects `task_name` + `parent_id` — Verify: trace assertions fail on missing fields.

### Testing & Quality
- [ ] Ticket: Add property tests for protocol/state invariants — Deliverable: `proptest` suites with fixed CI seeds — Verify: deterministic CI pass and nightly randomized coverage.
- [ ] Ticket: Add parser fuzz targets — Deliverable: `cargo fuzz` targets for packet parsing and archived payload access — Verify: nightly fuzz run with saved crashing inputs.
- [ ] Ticket: Add degradation-path integration tests — Deliverable: introspection failure isolation tests — Verify: data-plane continues while degradation signal is emitted.
- [ ] Ticket: Add load tests for budget gates — Deliverable: reproducible load scenario scripts — Verify: generated p99 latency + memory budget report.
- [ ] Ticket: Add `bolero` scenario corpus — Deliverable: stateful protocol/property suites — Verify: reproducible failures with minimized cases.
- [ ] Ticket: Add tracing profile tests — Deliverable: prod/local/debug profile assertions — Verify: JSON vs pretty output and console endpoint availability.

### DevOps / Delivery
- [ ] Ticket: CI pipeline integration for property/fuzz suites — Deliverable: CI smoke + nightly extended jobs — Verify: artifacts retained for failures.
- [ ] Ticket: Provision dashboards and alerts — Deliverable: latency/degradation dashboards with alert thresholds — Verify: synthetic alert fire drill.
- [ ] Ticket: Automate release gate evaluation — Deliverable: budget-gate check in release workflow — Verify: release blocked when thresholds fail.
- [ ] Ticket: Add local async-debug runbook — Deliverable: documented `tokio-console` workflow — Verify: engineer onboarding dry run.

### Docs / Developer Experience
- [ ] Ticket: Publish telemetry schema doc — Deliverable: metric names, labels, and cardinality rules — Verify: reviewed by platform/ops.
- [ ] Ticket: Document degraded introspection runbook — Deliverable: operational response guide — Verify: on-call dry run.
- [ ] Ticket: Document fuzz/property ownership — Deliverable: triage and regression policy — Verify: referenced in CONTRIBUTING.

## 6) Dependencies
- On earlier phases: requires Phase 01 correctness kernel and Phase 02 transport/persistence contracts.
- External dependencies: `tracing`, `tracing-subscriber`, `console-subscriber`, `metrics` stack, `proptest`, `bolero`, `cargo-fuzz`, and representative load-test environment.

## 7) Risks and mitigations
- Risk: telemetry overhead breaches latency targets.
  - Mitigation: benchmark instrumentation cost, sample where needed, avoid heavy formatting in hot path.
  - Early warning signal: p95/p99 regression immediately after instrumentation rollout.
- Risk: label cardinality explosion increases cost/noise.
  - Mitigation: schema governance and lint checks for disallowed dynamic labels.
  - Early warning signal: sudden time-series growth and scrape errors.
- Risk: fuzz/property jobs create flaky CI signal.
  - Mitigation: deterministic CI seeds, quarantine flaky cases, keep heavy randomization in nightly.
  - Early warning signal: repeated non-reproducible failures.

## 8) Test plan
- Unit: cache TTL/eviction, decode classification, schema validation helpers.
- Integration: decode pipeline correctness, failure isolation, telemetry emission shape.
- E2E: load scenarios capturing latency histograms and memory behavior with observability enabled.
- Performance/reliability: soak with instrumentation active, budget-gate report generation.
- Security: parser abuse/fuzz cases, redaction and no-secret-leak checks.

## 9) Rollout, migration, and rollback (if applicable)
- Rollout steps: feature-flag introspection path, enable in canary, then broader rollout once budgets hold.
- Migration/backfill: migrate dashboards to versioned schema with compatibility period.
- Rollback strategy: disable introspection-heavy features and keep core transport/persistence telemetry baseline.

## 10) Open questions (and default assumptions)
- Q: What exact p99 latency and memory thresholds block release?
  - Default assumption if unanswered: use production readiness policy defaults and enforce as hard gate.
- Q: Which fuzz targets are mandatory in CI vs nightly?
  - Default assumption if unanswered: smoke parser fuzz in CI, full corpus and long-run fuzz nightly.
- Q: What dashboard/alert completeness is required for GA?
  - Default assumption if unanswered: all four latency histograms plus degradation/error-rate alerts.
- Q: Should debug console instrumentation be enabled by default in local runs?
  - Default assumption if unanswered: enabled in explicit debug profile, opt-in for normal dev profile.

## 11) Hand-off notes to next phase
- Defer post-GA optimization and analytics enhancements.
- Preserve decode classifications and telemetry schema contracts for future iteration.
- Keep introspection failure semantics stable: degrade and signal, do not crash core data path.

--------------------
File: plan/phase-03-introspection-observability.md
# Phase 03 — Introspection + Observability

## Executive intent
- Deliver protocol-aware introspection and decode visibility that supports debugging and operations without destabilizing hot paths.
- Establish production-grade observability with structured traces, metrics, and latency distributions.
- Integrate property testing and fuzzing into CI to harden protocol/state correctness guarantees.
- Validate p99 latency and memory budgets under representative load before production readiness gates.

## Outcomes and success criteria
- Reflection and protocol-aware decode pipeline is operational with bounded resource usage.
- Tracing and metrics are emitted with stable schemas and key dimensions (`session_id`, `stream_id`, peer).
- Dashboards/alerts expose p50/p95/p99 for stream open, frame decode, persistence commit, replay first byte.
- Property-based tests and fuzz harnesses run in CI/nightly with actionable failure artifacts.
- Load tests demonstrate conformance with p99 latency and memory budget targets.
- Production profile emits structured JSON logs while local profile retains human-readable pretty logs.
- Async task traces are complete: each spawned task carries `task_name` and `parent_id` (when parent exists).
- Metrics cardinality is policy-enforced in code (no user-controlled dynamic labels).
- Latency budget attribution is available (queue wait, processing, I/O, persistence wait, backoff wait).
- Introspection execution remains inside explicit CPU/memory/concurrency budgets.
- Runtime self-protection guard transitions system to degraded mode under sustained saturation/memory/fd pressure.

### Definition of Done
- [ ] Introspection worker path is bounded, timeout-protected, and failure-isolated.
- [ ] Structured JSON logs and distributed tracing are enabled in production profile.
- [ ] Metrics coverage includes queue depths, drop counts, retries, and latency histograms.
- [ ] `proptest` suites and parser fuzz targets are integrated into automated pipelines.
- [ ] Budget gate reports are generated and reviewed for release decision.
- [ ] Local/dev tracing profile supports pretty output and `tokio-console` for actor/runtime debugging.
- [ ] `bolero` scenarios are integrated for stateful/property fuzz workflows.
- [ ] Metrics emission uses allowlisted labels via wrapper/macro linting.
- [ ] Structured internal event ring buffer is implemented and exported on degraded/fatal transitions.
- [ ] Deterministic chaos mode (seeded) is available for observability stress validation.
- [ ] Runtime self-protection guard is implemented and validated in overload scenarios.

## Scope
### In scope
- Reflection and decode pipeline implementation details.
- Tracing/metrics/logging instrumentation and dashboards.
- Property tests and fuzzing integration.
- Performance validation against latency and memory goals.

### Out of scope
- New transport protocol additions beyond QUIC/WS.
- Major data model redesign not required by observability/introspection goals.
- Post-GA product analytics features unrelated to operational telemetry.

## Architecture and Rust implementation notes
- **Crate/workspace boundaries**
  - Keep introspection logic in a dedicated module/worker to preserve isolation and avoid coupling to transport hot paths.
  - Keep observability contracts (metric names/labels, log schemas) centralized to avoid drift.
- **API boundaries and types**
  - Define typed decode outcomes (`DecodedFrame`, `DecodeErrorClass`) rather than opaque maps.
  - Keep reflection cache interfaces explicit about TTL, size limits, and invalidation triggers.
- **Error strategy**
  - Classify decode/introspection failures as non-fatal where possible; surface degraded status explicitly.
  - Preserve failure context for triage while preventing secret leakage.
- **Async strategy**
  - Enforce timeouts for reflection probes and decode tasks.
  - Use bounded concurrency for CPU-heavy decode/transforms; avoid unbounded fan-out.
- **Serialization**
  - Validate archived payload access when using zero-copy formats; reject invalid payloads deterministically.
  - Maintain backward-compatibility/versioning notes for telemetry payload changes.
- **Observability**
  - `tracing` spans around I/O and decode boundaries.
  - Use `tracing-subscriber` layer split: JSON in production, pretty logs in local/dev.
  - Enable `console-subscriber` in local/dev debug profile for async task/latency/channel insight.
  - Require spawned task spans to include `task_name` + `parent_id` fields.
  - Metrics histograms/counters/gauges aligned with SLO reporting.
  - Enforce metrics label allowlist wrappers to prevent cardinality blowups.
  - Add latency decomposition histograms: queue wait, processing, I/O wait, persistence wait, backoff wait.
  - Maintain bounded internal event ring buffer for deterministic postmortem.
  - Structured logs in JSON with redacted sensitive fields.
- **Isolation budgets**
  - Enforce introspection budget via semaphores + resource guards:
    - max concurrent introspection tasks
    - max memory budget for introspection buffers/cache
    - max CPU utilization share for introspection workers
- **Security basics**
  - Enforce decode/frame limits to prevent parser/resource abuse.
  - Ensure no secret-bearing payloads leak via logs, traces, or metrics labels.

## Work breakdown (issue-sized)
### Engineering
- [ ] Implement reflection cache and lookup workflow — bounded cache with TTL/cap policy (backend engineer).
- [ ] Implement protocol-aware decode pipeline — typed decode artifacts and error classes (backend engineer).
- [ ] Add timeout/cancellation wrappers around introspection/decode operations (backend engineer).
- [ ] Instrument tracing spans at transport, decode, persistence, and replay boundaries (backend engineer).
- [ ] Add metrics emission for latency histograms and queue/drop counters (backend engineer).
- [ ] Create observability schema module — canonical metric/log field definitions (backend engineer).
- [ ] Add subscriber profile wiring — production JSON vs local pretty + optional console layer (backend engineer).
- [ ] Enforce spawn instrumentation contract in shared runtime helpers (`task_name`, `parent_id`) (backend engineer).
- [ ] Implement metrics label policy wrappers/macros — allowlist enforcement and dynamic-label blocking (backend engineer).
- [ ] Implement latency attribution metrics pipeline — queue/process/I-O/persistence/backoff histograms (backend engineer).
- [ ] Implement introspection budget guards — cpu/memory/concurrency enforcement in worker runtime (backend engineer).
- [ ] Implement structured internal event ring buffer — bounded event log with export on failure/degrade (backend engineer).
- [ ] Add deterministic chaos mode hooks — seeded delay/drop/reset/slow-storage injection points (backend engineer).
- [ ] Implement runtime self-protection controller — threshold monitoring + degraded mode transition logic (backend engineer).

### Testing & Quality
- [ ] Add `proptest` suites for state transitions and protocol round-trip invariants (test engineer).
- [ ] Add fuzz targets for packet parsing and archived payload validation (test engineer).
- [ ] Add decode pipeline integration tests with malformed/oversized inputs (test engineer).
- [ ] Add load test scenarios for p99 latency + memory budget verification (test engineer).
- [ ] Add regression tests ensuring introspection failure does not crash data-plane flow (test engineer).
- [ ] Add `bolero` model/scenario tests for protocol and state-machine invariants (test engineer).
- [ ] Add tracing profile integration tests (prod JSON and local pretty/console) (test engineer).
- [ ] Add metric cardinality policy tests — dynamic/user labels must be rejected at compile/runtime policy boundary (test engineer).
- [ ] Add latency attribution integrity tests — end-to-end checks for decomposition histogram emission (test engineer).
- [ ] Add introspection budget enforcement tests — workload cannot exceed configured cpu/memory/concurrency ceilings (test engineer).
- [ ] Add seeded chaos reproducibility tests — same seed produces same injected-fault timeline (test engineer).
- [ ] Add internal event-log correctness tests — ring buffer ordering, bounds, and export behavior (test engineer).
- [ ] Add runtime self-protection tests — overload triggers admission control + degraded signaling before collapse (test engineer).

### DevOps / Delivery
- [ ] Integrate `proptest` and fuzz jobs (CI/nightly split) with artifact retention (platform engineer).
- [ ] Deploy dashboards and alert rules for key latencies and degradation signals (platform engineer).
- [ ] Add release gate automation that evaluates latency/memory thresholds (platform engineer).
- [ ] Add local debug profile docs/tooling for `tokio-console` attachment (platform engineer).
- [ ] Add chaos profile execution pipeline (seeded) in nightly reliability jobs (platform engineer).
- [ ] Add runtime self-protection dashboards/alerts (queue saturation, memory, fd thresholds) (platform engineer).

### Documentation
- [ ] Document telemetry schema and cardinality rules (tech lead).
- [ ] Document metrics label policy and forbidden-label classes (tech lead).
- [ ] Document latency attribution model and p99 triage workflow (tech lead).
- [ ] Publish runbook for interpreting degraded introspection states (tech lead).
- [ ] Publish deterministic chaos usage guide (seed management + replay workflow) (tech lead).
- [ ] Publish runtime self-protection runbook (thresholds, actions, recovery procedures) (tech lead).
- [ ] Document fuzz/property-test ownership and triage process (tech lead).

## Dependencies
- **Internal dependencies**
  - Requires completed Phase 01 foundations and Phase 02 transport/persistence behavior.
- **External dependencies**
  - `tracing`, `tracing-subscriber`, `console-subscriber`, `metrics` + exporter, `proptest`, `bolero`, `cargo-fuzz` toolchain.
  - Load-test environment with representative traffic and controllable resource constraints.

## Risks and mitigations
- Risk: Observability overhead increases latency on hot path.
  - Mitigation: sample strategically, benchmark instrumentation overhead, keep expensive formatting off hot path.
- Risk: Metrics label cardinality explosion.
  - Mitigation: enforce schema guidelines, deny dynamic labels, and gate emission through allowlist wrappers.
- Risk: Fuzz/proptest instability causes CI noise.
  - Mitigation: deterministic seeds for CI smoke runs; longer randomized runs in nightly pipeline.

## Test plan
- Unit tests: reflection cache eviction/TTL behavior; decode error classification.
- Integration tests: decode pipeline with valid/invalid frames; observability emission correctness.
- E2E / system tests: load scenarios collecting latency histograms and memory curves.
- Non-functional tests (load, soak, security): fuzzing, parser abuse tests, long-running soak with observability enabled.

## Rollout / migration plan (if applicable)
- Introduce observability schema versioning to avoid dashboard breakage.
- Stage introspection features behind feature flags until performance budgets pass.
- Roll forward with canary thresholds; rollback by disabling introspection-heavy features while preserving core transport.

## Open questions
- Q: What exact p99 latency and memory budget thresholds are release-blocking?
  - Default assumption if unanswered: use thresholds defined in production readiness gate policy document.
- Q: Which fuzz targets are mandatory in CI versus nightly due to runtime cost?
  - Default assumption if unanswered: parser smoke fuzz in CI, extended corpus/nightly fuzz runs.
- Q: What level of dashboard/alert completeness is required before GA sign-off?
  - Default assumption if unanswered: all four mandated latency histograms plus degradation/error-rate alerts.
- Q: Should `tokio-console` be enabled automatically in `dev` profile or only behind an explicit flag?
  - Default assumption if unanswered: enabled in dedicated debug profile, opt-in for normal dev runs.
- Q: What exact introspection isolation budget defaults should ship for OSS profile (CPU%, MB, concurrency)?
  - Default assumption if unanswered: conservative defaults with explicit override and alerting.

## Notes for future phases
- Defer post-GA optimizations (e.g., selective unsafe micro-optimizations) until profiling proves bottlenecks.
- Defer non-operational analytics enhancements to product roadmap after production hardening.

--------------------
File: plan/phase-04-perfect-oss-alternative-expanded.md
# Phase 04 — Perfect OSS Alternative (Target-State) (Expanded)

> Source: phase-04-perfect-oss-alternative.md
> Last expanded: 2026-02-13
> Intent: This document expands the original phase with execution details. It does not change scope.

## 0) Original phase (verbatim)
```markdown
# Phase 04 — Perfect OSS Alternative (Target-State)

## Executive intent
- Evolve Grip from a strong OSS tunnel into a best-in-class, production-native open platform that can exceed ngrok for self-hosted control, transparency, and extensibility.
- Preserve MVP ergonomics while adding enterprise-grade reliability, governance, and ecosystem compatibility.
- Preserve developer joy at scale through actionable diagnostics and live operational visibility, not raw infrastructure errors.

## Target-state outcomes
- Multi-tenant, policy-driven platform with project/workspace isolation and auditable RBAC.
- Multi-region edge topology with weighted routing and disaster recovery workflows.
- Advanced endpoint products: HTTP/TCP/TLS, wildcard/custom domains, policy hooks, and traffic controls.
- Rich ecosystem compatibility: migration tooling, compatibility profile for common ngrok workflows, SDK/API stability guarantees.
- Operational excellence: automated SLO gating, chaos-tested resilience, replay/introspection workflows that remain non-disruptive.
- Operator experience includes stable CLI/TUI surfaces with real-time status and actionable remediation guidance.
- Multi-region consistency contract is explicit by data class (strong/eventual/non-replicated).
- Control-plane mutating APIs are idempotent with request identity + dedup guarantees.

### Definition of Done
- [ ] Production topology supports horizontal scale and region failover with tested runbooks.
- [ ] Full token/session governance includes scope-based credentials, audit logs, and rotation policy automation.
- [ ] Observability stack provides cost-safe high-cardinality controls and standardized telemetry contracts.
- [ ] Platform compatibility report published for migration scenarios and known gaps.
- [ ] Performance/security gates pass under prolonged adversarial and failure-injection test suites.
- [ ] Async task instrumentation contract (`task_name`, `parent_id`) is continuously enforced and audited platform-wide.
- [ ] Operator-facing errors expose structured codes and remediation text (no raw runtime internals by default).
- [ ] Consistency contract is implemented and tested across region failover scenarios.
- [ ] Plugin/policy execution is process-isolated with enforceable CPU/memory/time quotas.
- [ ] All mutating control-plane APIs require idempotency keys and dedup storage/expiry policy.

## Scope
### In scope
- Enterprise-grade control plane and governance.
- Multi-region edge architecture and resilience.
- Advanced developer productivity and migration path tooling.
- SLO/SLA-aligned operational hardening.

### Out of scope
- Proprietary lock-in behaviors that reduce OSS portability.
- Features that violate bounded-resource/no-panic core constraints.

## Strategic workstreams
1. **Platform Governance**
   - Workspaces, teams, scoped tokens, audit trails, policy engine, idempotent mutation semantics.
   - Request identity model (`RequestId`, idempotency key, dedup retention/expiry policy).
2. **Global Reliability**
   - Region-aware routing, failover orchestration, state convergence, recovery drills, explicit consistency classes.
3. **Compatibility + Migration**
   - CLI/API compatibility profile, migration assistant, declarative tunnel configs.
4. **Operational Maturity**
   - Automated release gates, cost/latency budgets, proactive anomaly detection.
   - Environment-aware telemetry UX: production JSON telemetry, local pretty + interactive diagnostics.
5. **Extensibility**
   - Stable plugin/event hooks for auth, policy checks, and endpoint lifecycle integrations.
   - Process-boundary execution model with explicit IPC protocol, killable sandbox, and resource quotas.

## Guardrails
- Any added feature must preserve deterministic overload behavior and explicit backpressure.
- Observability and introspection remain bounded and optional relative to data-plane success.
- Security-sensitive features require threat model updates and redaction-by-default logging.
- Keep data-plane metadata on zero-copy validated serialization (`rkyv` + validation) and preserve buffer-pooling strategy in all new high-throughput paths.
- Consistency classes are contractually documented:
  - strong consistency: auth + config mutations
  - eventual consistency: telemetry/analytics
  - non-replicated or ephemeral: transient session runtime state
- Plugins/policies never run in-process with core transport/runtime.

```

## 1) Scope expansion and delivery framing
- This phase is a long-horizon product and platform scale-up rather than a single release train.
- Work should execute in capability increments (governance, multi-region, migration, ops hardening, extensibility), each independently releasable.
- Backward compatibility for existing OSS workflows is mandatory at each increment.
- Developer experience quality is a first-class release gate: actionable diagnostics and trustworthy live status are required.

## 2) Architecture implications (Rust-first)
- **Control-plane partitioning**
  - Introduce explicit tenant/workspace ownership boundaries in all control-plane entities.
  - Require authenticated identity context (`actor_id`, `workspace_id`, `project_id`) on every mutating API call.
  - Require idempotency identity on every mutating API call (`RequestId` + idempotency key + dedup window).
- **Policy evaluation path**
  - Add a policy engine interface with deterministic timeout and fallback semantics.
  - Policy checks must be side-effect free on timeout/error (deny-by-default unless explicitly configured otherwise).
- **Diagnostics and operator UX**
  - Keep operator-facing failures on structured diagnostics (`miette`) with stable codes/help text.
  - Maintain interactive status/operations surfaces (`ratatui`) for real-time confidence during incidents and migration.
- **Global routing and edge topology**
  - Add region-aware edge registry with weighted endpoint routing and health-state convergence.
  - Route decision contracts must expose reason codes for debugging and auditability.
- **State convergence and failover**
  - Define replicated metadata consistency class (strong for auth/config, eventual for non-critical telemetry).
  - Failover workflow must prioritize control-plane correctness over temporary data-plane throughput peaks.
- **Plugin/event extensibility**
  - Define stable versioned hook contracts and capability negotiation.
  - Isolate plugins out-of-process with explicit IPC contracts; enforce resource quotas and timeout budgets.
  - Runtime must be able to terminate plugin workers independently without impacting core transport path.
- **Async observability contract**
  - Preserve mandatory spawn instrumentation (`task_name`, `parent_id`) for every runtime task, including plugin and policy workers.

## 3) Workstreams expanded into execution tracks
### Track A — Platform governance
- [ ] Implement workspace/project hierarchy model with immutable ownership relationships.
- [ ] Add RBAC role templates and custom policy bindings with audit logging.
- [ ] Implement scoped token issuance, expiry policies, and automatic rotation workflows.
- [ ] Add compliance export surfaces (audit stream, signed audit snapshots, retention controls).
- [ ] Add control-plane idempotency model (`RequestId`, idempotency key, dedup storage + expiry policy).

### Track B — Multi-region reliability
- [ ] Build region registry and health dissemination channel with bounded staleness targets.
- [ ] Implement weighted routing strategy supporting failover tiers and brownout behavior.
- [ ] Add DR runbook automation for region evacuation, traffic cutover, and rejoin.
- [ ] Validate recovery-point/recovery-time objectives via scheduled game days.
- [ ] Validate consistency contract by data class (strong/eventual/non-replicated) under partition/failover tests.

### Track C — Compatibility and migration
- [ ] Publish compatibility profile covering core ngrok CLI/API workflows and known deltas.
- [ ] Build migration assistant for config translation and dry-run validation.
- [ ] Add import/export format with schema versioning and forward-compatibility notes.
- [ ] Produce migration cookbook examples for single-tenant and multi-tenant operators.

### Track D — Operational maturity
- [ ] Add SLO gate automation to release pipelines (latency, error-rate, saturation, cost).
- [ ] Implement chaos suite for dependency outages, region partition, and control-plane overload.
- [ ] Add budget alarms with progressive enforcement (warn → block) and exception workflow.
- [ ] Standardize incident telemetry bundles for postmortem reproducibility.
- [ ] Keep environment-aware observability profile split (production JSON, local pretty + runtime console tooling).
- [ ] Maintain interactive operator status UX (`ratatui`) for live system confidence during rollout/failover.

### Track E — Extensibility
- [ ] Define versioned hook lifecycle (`pre_auth`, `post_auth`, `policy_eval`, `endpoint_lifecycle`).
- [ ] Ship plugin SDK contracts with compatibility tests and semver policy.
- [ ] Add process-boundary IPC protocol and sandbox/quota enforcement for extension execution.
- [ ] Provide extension certification checklist (security, latency, resource profile).

## 4) Dependencies
- Requires completion and stable operation of Phases 01–03 foundations.
- Requires production observability baseline with cost/cardinality controls.
- Requires deployment infrastructure supporting multi-region topology and game-day execution.
- Requires continued support for: `miette`, `ratatui`, `rkyv`/`bytecheck`, `sharded-slab`, and async runtime diagnostics tooling.

## 5) Risks and mitigations
- **Risk:** Multi-region control-plane complexity creates consistency bugs.
  - **Mitigation:** Explicit consistency classes, fault-injection tests, and decision-log replay tooling.
- **Risk:** Policy/plugin layers add latency variance.
  - **Mitigation:** Hard timeout budgets, async isolation pools, and fallback behavior contracts.
- **Risk:** Compatibility ambitions expand scope uncontrollably.
  - **Mitigation:** Publish compatibility tiers and ship to tiered milestones with clear exclusions.
- **Risk:** Operational gates block delivery due to immature metrics.
  - **Mitigation:** Introduce staged gate strictness with calibration windows and baseline tracking.

## 6) Suggested milestone sequence
1. Governance baseline + audit logging (single-region).
2. Multi-region routing and failover MVP.
3. Compatibility profile v1 + migration assistant beta.
4. Chaos-tested SLO-gated release process.
5. Extensibility SDK + certified plugin flow.

## 7) Test plan
- **Unit tests:** RBAC/policy evaluation, token scope validation, routing decision correctness.
- **Integration tests:** multi-region convergence, failover drills, plugin timeout/isolation behavior.
- **E2E tests:** migration assistant round-trip, compatibility scenario matrix, incident workflow validation.
- **Resilience tests:** prolonged chaos campaigns for region/network/dependency faults.
- **Security tests:** privilege-escalation attempts, token misuse, audit tamper detection, extension sandbox escapes.

## 8) Rollout and migration strategy
- Use progressive enablement by workspace tier (internal → design partners → broad OSS operators).
- Keep compatibility shims available for at least one minor-version window after each breaking delta announcement.
- Use feature flags for policy/plugin paths with fast-disable controls.
- Publish operator runbooks and upgrade guides before each milestone reaches default-on.

## 9) Open questions (with defaults)
- Q: What compatibility tier is mandatory for declaring parity with common ngrok workflows?
  - Default: Tier-1 covers core tunnel lifecycle, auth, domain binding, and traffic inspection commands.
- Q: What RTO/RPO targets are required for OSS and enterprise reference deployments?
  - Default: start with RTO ≤ 15 minutes and RPO ≤ 5 minutes for control-plane metadata.
- Q: What extension security model is minimum viable for third-party plugins?
  - Default: signed packages, explicit capability grants, timeout + memory quotas, and deny-by-default network access.
- Q: What minimum operator UX baseline is non-negotiable for target-state releases?
  - Default: structured diagnostics + live status dashboard + bounded introspection with no impact on data-plane success path.

## 10) Hand-off notes
- Preserve no-panic and bounded-resource invariants from foundational phases as non-negotiable constraints.
- Treat compatibility docs and migration tooling as first-class deliverables, not post-release add-ons.
- Keep policy/extensibility APIs versioned and stability-scoped to avoid ecosystem churn.
- Do not regress mandatory task span metadata (`task_name`, `parent_id`) or hot-path serialization/allocation constraints (`rkyv` validation + pooled buffers).

--------------------
File: plan/phase-04-perfect-oss-alternative.md
# Phase 04 — Perfect OSS Alternative (Target-State)

## Executive intent
- Evolve Grip from a strong OSS tunnel into a best-in-class, production-native open platform that can exceed ngrok for self-hosted control, transparency, and extensibility.
- Preserve MVP ergonomics while adding enterprise-grade reliability, governance, and ecosystem compatibility.
- Preserve developer joy at scale through actionable diagnostics and live operational visibility, not raw infrastructure errors.

## Target-state outcomes
- Multi-tenant, policy-driven platform with project/workspace isolation and auditable RBAC.
- Multi-region edge topology with weighted routing and disaster recovery workflows.
- Advanced endpoint products: HTTP/TCP/TLS, wildcard/custom domains, policy hooks, and traffic controls.
- Rich ecosystem compatibility: migration tooling, compatibility profile for common ngrok workflows, SDK/API stability guarantees.
- Operational excellence: automated SLO gating, chaos-tested resilience, replay/introspection workflows that remain non-disruptive.
- Operator experience includes stable CLI/TUI surfaces with real-time status and actionable remediation guidance.
- Multi-region consistency contract is explicit by data class (strong/eventual/non-replicated).
- Control-plane mutating APIs are idempotent with request identity + dedup guarantees.

### Definition of Done
- [ ] Production topology supports horizontal scale and region failover with tested runbooks.
- [ ] Full token/session governance includes scope-based credentials, audit logs, and rotation policy automation.
- [ ] Observability stack provides cost-safe high-cardinality controls and standardized telemetry contracts.
- [ ] Platform compatibility report published for migration scenarios and known gaps.
- [ ] Performance/security gates pass under prolonged adversarial and failure-injection test suites.
- [ ] Async task instrumentation contract (`task_name`, `parent_id`) is continuously enforced and audited platform-wide.
- [ ] Operator-facing errors expose structured codes and remediation text (no raw runtime internals by default).
- [ ] Consistency contract is implemented and tested across region failover scenarios.
- [ ] Plugin/policy execution is process-isolated with enforceable CPU/memory/time quotas.
- [ ] All mutating control-plane APIs require idempotency keys and dedup storage/expiry policy.

## Scope
### In scope
- Enterprise-grade control plane and governance.
- Multi-region edge architecture and resilience.
- Advanced developer productivity and migration path tooling.
- SLO/SLA-aligned operational hardening.

### Out of scope
- Proprietary lock-in behaviors that reduce OSS portability.
- Features that violate bounded-resource/no-panic core constraints.

## Strategic workstreams
1. **Platform Governance**
   - Workspaces, teams, scoped tokens, audit trails, policy engine, idempotent mutation semantics.
   - Request identity model (`RequestId`, idempotency key, dedup retention/expiry policy).
2. **Global Reliability**
   - Region-aware routing, failover orchestration, state convergence, recovery drills, explicit consistency classes.
3. **Compatibility + Migration**
   - CLI/API compatibility profile, migration assistant, declarative tunnel configs.
4. **Operational Maturity**
   - Automated release gates, cost/latency budgets, proactive anomaly detection.
   - Environment-aware telemetry UX: production JSON telemetry, local pretty + interactive diagnostics.
5. **Extensibility**
   - Stable plugin/event hooks for auth, policy checks, and endpoint lifecycle integrations.
   - Process-boundary execution model with explicit IPC protocol, killable sandbox, and resource quotas.

## Guardrails
- Any added feature must preserve deterministic overload behavior and explicit backpressure.
- Observability and introspection remain bounded and optional relative to data-plane success.
- Security-sensitive features require threat model updates and redaction-by-default logging.
- Keep data-plane metadata on zero-copy validated serialization (`rkyv` + validation) and preserve buffer-pooling strategy in all new high-throughput paths.
- Consistency classes are contractually documented:
  - strong consistency: auth + config mutations
  - eventual consistency: telemetry/analytics
  - non-replicated or ephemeral: transient session runtime state
- Plugins/policies never run in-process with core transport/runtime.

--------------------
File: plan/phases-index.md
# Phases Index

This index expands the canonical implementation plan in `init.md` into execution-ready phase documents.

| Phase | Original | Expanded | Outcome summary |
|---|---|---|---|
| Phase 00 — OSS MVP (Better) | [phase-00-oss-mvp.md](./phase-00-oss-mvp.md) | N/A | Defines a practical, self-hostable MVP focused on CLI UX (`clap`), actionable diagnostics (`miette`), live status (`ratatui`), and foundational governance artifacts (`docs/adr`, `RED_LINES.md`). |
| Phase 01 — Correctness Kernel | [phase-01-correctness-kernel.md](./phase-01-correctness-kernel.md) | [phase-01-correctness-kernel-expanded.md](./phase-01-correctness-kernel-expanded.md) | Establishes typed domain invariants, typestate session flow, standardized actor trait contracts, explicit supervision/drain semantics, hard resource budgets, fairness controls, and mandatory task span instrumentation. |
| Phase 02 — Transport + Persistence | [phase-02-transport-persistence.md](./phase-02-transport-persistence.md) | [phase-02-transport-persistence-expanded.md](./phase-02-transport-persistence-expanded.md) | Delivers QUIC/WS deterministic trace parity, pooled-buffer hot paths (`sharded-slab`), mandatory `rkyv` metadata handling, explicit commit policy/replay caps, and resilience under network faults. |
| Phase 03 — Introspection + Observability | [phase-03-introspection-observability.md](./phase-03-introspection-observability.md) | [phase-03-introspection-observability-expanded.md](./phase-03-introspection-observability-expanded.md) | Adds bounded introspection/decode visibility, cardinality-safe telemetry policy, latency attribution, deterministic chaos mode, internal event logging, and property/fuzz hardening with release budgets. |
| Phase 04 — Perfect OSS Alternative (Target-State) | [phase-04-perfect-oss-alternative.md](./phase-04-perfect-oss-alternative.md) | [phase-04-perfect-oss-alternative-expanded.md](./phase-04-perfect-oss-alternative-expanded.md) | Captures the long-horizon path to exceed ngrok with multi-region consistency contracts, process-isolated plugins, idempotent control-plane APIs, governance, migration tooling, and operational excellence. |


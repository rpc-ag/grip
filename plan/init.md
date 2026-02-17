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
- Every spawned async task is instrumented with a tracing span that includes `task_name` and `parent_id` (`parent_id="root"` when no parent span exists).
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
Top-level/reporting errors must also implement `miette::Diagnostic` so CLI users get actionable help text, stable error codes, and remediation guidance.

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
- JSON decode in hot observability path: keep `serde_json` as default; allow `simd-json` behind feature flag only if benchmarks show >=10% p95 decode-latency improvement with no correctness regressions.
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
  - local/dev: human-readable pretty logs by default; `console-subscriber` enabled only in `debug` profile or explicit opt-in.
- Every `tokio::spawn` task must be wrapped in an instrumented span with:
  - `task_name` (human-readable)
  - `parent_id` (always present; use `root` when no parent context exists)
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
  - warning at queue depth `>90%` capacity sustained for `30s`
  - degraded mode trigger at queue depth `>95%` capacity sustained for `60s`
- Introspection isolation budget is enforced:
  - CPU cap `15%`
  - memory cap `256 MiB`
  - max concurrent introspection tasks `4`

### 6.3 Benchmark + Test Mandates
- Criterion benchmarks for framing and routing hot paths.
- Property-based tests (`proptest`) for:
  - state machine transitions
  - protocol round-trip invariants
  - backpressure behavior under burst load
- Fuzzing (`cargo-fuzz`) for packet parser + archived payload validation.
- Scenario/property fuzz suites through `bolero`; model-check a mandatory critical invariant set with `kani` in nightly CI (connection transitions, auth/session typestate, backpressure contracts).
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
- Zeroize token material after use; if a path cannot zeroize due ownership/runtime constraints, document it as a security exception with owner and remediation plan.
- Opaque token type; avoid accidental logging via `Debug` redaction wrapper.
- Use constant-time comparison for all secret material comparisons.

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
- Establish feature-profile scaffolding (`production`, `debug`, `chaos`, `introspection`) with explicit defaults (`production` default; others opt-in only).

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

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

### 3.5 Backpressure Contract (End-to-End)
At each boundary, define capacity + overflow behavior:
- inbound socket -> decode queue (bounded)
- decode -> routing queue (bounded)
- routing -> persistence queue (bounded)
- replay reads -> network sink windowed chunking

Overflow options:
- control-plane: reject with explicit overload error
- telemetry/logging: lossy with dropped-count metric
- replay: suspend producer and surface UI status `Backpressured`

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

### 4.2 Packet Representation
Avoid heap-heavy packet fields in hot path:
- prefer fixed-size fields for headers
- use borrowed views (`&[u8]`) / `Bytes` for payload segments
- parse-on-demand for debug/observability

`rkyv` remains viable if validation is enforced before access (`bytecheck`) and versioning strategy is explicit.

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

### 6.2 Instrumentation Requirements
- Tracing: `tracing` + `tracing-subscriber` with span fields (`session_id`, `stream_id`, `peer`).
- Metrics: `metrics` + exporter (Prometheus/OpenTelemetry).
- Structured logs only (JSON in production).
- p50/p95/p99 latency histograms for:
  - stream open
  - frame decode
  - persistence commit
  - replay start-to-first-byte

### 6.3 Benchmark + Test Mandates
- Criterion benchmarks for framing and routing hot paths.
- Property-based tests (`proptest`) for:
  - state machine transitions
  - protocol round-trip invariants
  - backpressure behavior under burst load
- Fuzzing (`cargo-fuzz`) for packet parser + archived payload validation.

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

---

## 8. Revised Implementation Plan

### Phase 0 — OSS MVP (Weeks 0-3)
- Ship core end-user workflow: edge startup, CLI auth, `http/tcp` tunnel creation, and live status.
- Implement minimal control API (tunnel create/list/delete) and token validation.
- Deliver deterministic public endpoint routing behavior and single-node self-host deployment docs.

**Exit criteria:** a new user can self-host and expose a local service in <15 minutes with documented steps.

### Phase 1 — Correctness Kernel (Weeks 4-7)
- Define core types/newtypes + state machine enums.
- Implement error hierarchy with exhaustive mapping.
- Build actor skeleton with bounded channels and cancellation.
- Ship deterministic graceful shutdown.

**Exit criteria:** no panic paths in integration tests; bounded-memory soak run passes.

### Phase 2 — Transport + Persistence (Weeks 8-11)
- QUIC primary + WS fallback with identical control semantics.
- redb persistence actor with replay chunk streaming.
- Backpressure instrumentation and overload responses.

**Exit criteria:** stable under induced packet loss + reconnect storm test.

### Phase 3 — Introspection + Observability (Weeks 12-15)
- Reflection and protocol-aware decode pipeline.
- Structured tracing + metrics dashboards.
- Property tests and fuzz harness integrated in CI.

**Exit criteria:** p99 latency and memory budget targets met in load tests.

### Phase 4 — Perfect OSS Alternative (Target-State)
- Multi-tenant governance (scoped credentials, RBAC, auditability) and migration compatibility profile.
- Multi-region reliability model with tested failover runbooks.
- Automated SLO/security readiness gates with bounded introspection overhead.

**Exit criteria:** platform demonstrates production-grade operability while preserving OSS portability and bounded-resource guarantees.

---

## 9. Production Readiness Gates
Before GA, all must pass:
- Soak test (24h) with packet loss, disconnect churn, and replay load.
- Resource chaos tests (`EMFILE`, low-memory pressure, disk latency injection).
- Shutdown integrity test (no data-loss beyond explicitly lossy telemetry path).
- Security review for DoS vectors + unsafe blocks.

If any gate fails, launch is blocked.

## 10. Final Position
Grip should not be “a tunnel that usually works.” It must be a deterministic transport substrate with explicit failure semantics, bounded resource usage, and Rust-enforced invariants. If it cannot prove behavior under stress, it is not production-ready.

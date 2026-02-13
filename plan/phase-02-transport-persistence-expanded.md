# Phase 02 — Transport + Persistence (Expanded)

> Source: phase-02-transport-persistence.md
> Last expanded: 2026-02-12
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
- Reconnect behavior uses jittered backoff with bounded retries and clear terminal error states.
- Persistence actor writes and replay chunk streaming function under bounded memory constraints.
- Backpressure metrics and overload responses are emitted and observable for each queue boundary.
- Induced packet-loss and reconnect-storm tests meet stability targets from plan exit criteria.

### Definition of Done
- [ ] QUIC primary path is production-usable with configurable flow-control profiles.
- [ ] WS fallback path supports equivalent control semantics and error mapping.
- [ ] Persistence/replay path uses bounded queues and deterministic overflow handling.
- [ ] Replay start-to-first-byte and persistence commit latency metrics are emitted.
- [ ] Fault-injection tests for packet loss and reconnect storms pass.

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
- **Error strategy**
  - Map QUIC/WS-specific failures into `TransportError` variants with recoverable vs terminal classification.
  - Persist layer failures map into `StorageError`, surfaced with context to callers.
- **Async strategy**
  - Tokio for network I/O.
  - Bounded semaphore around reconnect attempts and CPU-heavy serialization/deserialization if needed.
  - Enforce handshake/auth timeouts and per-operation deadlines.
- **Persistence approach**
  - Use redb-owned write actor pattern with serialized writes and explicit backpressure.
  - Define schema ownership and migration discipline before broad feature expansion.
- **Serialization**
  - Prefer `Bytes`/borrowed slices for frame payloads and chunked replay responses.
  - Assumption: archived payload approach remains under validation rules when enabled.
- **Observability**
  - Trace spans around connect, handshake, stream-open, persist-commit, replay-read.
  - Metrics for reconnect attempts, backoff stage, queue depth, dropped telemetry, replay throughput.
- **Security basics**
  - Enforce input/frame size limits and decode depth guards at transport ingress.
  - Keep token handling opaque and redact sensitive values in logs.

## Work breakdown (issue-sized)
### Engineering
- [ ] Implement QUIC transport adapter — operational connect/send/receive path (backend engineer) — include flow-control profile config.
- [ ] Implement WS fallback adapter — parity control-plane behavior (backend engineer) — align protocol semantics with QUIC path.
- [ ] Create shared transport conformance harness — protocol-semantic parity checks (backend engineer) — one suite, two adapters.
- [ ] Add reconnect state machine policies — jittered exponential backoff with cap (backend engineer) — include partition handling.
- [ ] Implement persistence actor integration — write/read APIs and bounded queue contracts (backend engineer).
- [ ] Implement replay chunk streaming — windowed async streaming API (backend engineer) — backpressure-aware.
- [ ] Implement overload response mapping by boundary — explicit errors/status codes (backend engineer).

### Testing & Quality
- [ ] Add integration tests for QUIC and WS handshake/auth timeout handling (test engineer).
- [ ] Add packet-loss simulation tests — transport resiliency assertions (test engineer).
- [ ] Add reconnect-storm tests — bounded retry + herd-avoidance behavior (test engineer).
- [ ] Add persistence crash-recovery and replay correctness tests (test engineer).
- [ ] Add memory-bound replay tests — ensure no unbounded buffering (test engineer).

### DevOps / Delivery
- [ ] Add environment-configured transport profiles — dev/default/high-throughput (platform engineer).
- [ ] Add metrics exporter wiring for transport and persistence KPIs (platform engineer).
- [ ] Add chaos-test CI/nightly job hooks for packet loss and reconnect churn (platform engineer).

### Documentation
- [ ] Document transport parity contract and protocol invariants (tech lead).
- [ ] Document persistence queue capacities and overload policies (tech lead).
- [ ] Write operator guidance for degraded mode (e.g., WS fallback active, EMFILE handling) (tech lead).

## Dependencies
- **Internal dependencies**
  - Phase 01 actor runtime, typed errors, and shutdown primitives must be in place.
- **External dependencies**
  - `quinn`, `tokio-tungstenite`, `redb`, `tokio`, `tracing`, metrics exporter stack.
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

## Notes for future phases
- Defer full reflection/decode and protocol-introspection enrichment to Phase 03.
- Defer CI integration of fuzz/property suites to Phase 03 hardening.
```

## 1) Executive intent
- Deliver transport reliability with QUIC primary and WS fallback under one semantic contract.
- Keep persistence/replay operationally safe via bounded pipelines and explicit ownership.
- Enforce backpressure at every ingress and storage boundary so overload behavior is deterministic.
- Prove resilience with fault-injection tests before calling the phase done.

## 2) Outcomes and success criteria
### Acceptance criteria
- Shared conformance suite passes for both QUIC and WS adapters with identical control outcomes.
- Reconnect policy applies jittered exponential backoff, cap, and terminal states with emitted reason codes.
- Persistence write queue and replay pipeline remain bounded; no unbounded buffering in steady-state load tests.
- Metrics available for commit latency, replay first-byte latency, reconnect attempts, queue saturation, and overflow rejects.
- Packet-loss and reconnect-storm scenarios meet exit criteria: no panic, bounded retries, and successful recovery path.

### Definition of Done
- [ ] QUIC and WS adapters implement a shared `TransportAdapter` contract and pass conformance tests.
- [ ] Handshake/auth, read/write, and close semantics are consistent across adapters.
- [ ] Persistence actor uses explicit queue capacity and deterministic overflow policy.
- [ ] Replay streaming is chunked/windowed with explicit cancellation and timeout behavior.
- [ ] CI includes chaos/fault test jobs for transport loss and reconnect storms.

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
- Error handling:
  - `TransportError` with `Recoverable` vs `Terminal` classification.
  - `StorageError` for commit/read/replay boundaries with durable context.
- Async model:
  - Timeouts for connect/handshake/send/receive/replay chunk operations.
  - Semaphore-limited reconnect attempts to avoid herd behavior.
  - Cancellation-aware replay streams to stop work immediately on client disconnect.
- Persistence/migrations:
  - Assumption: storage schema already exists from prior baseline.
  - Keep migrations additive; gate incompatible changes behind explicit migration step.
- Observability:
  - Trace spans: `transport.connect`, `transport.handshake`, `persist.commit`, `replay.chunk`.
  - Metrics: reconnect counters, queue depth gauges, latency histograms, overflow rejects.
- Security basics:
  - Enforce frame size limits and decode guardrails on ingress.
  - Redact credentials/tokens in transport logs.

## 5) Work breakdown into tickets
### Engineering
- [x] Ticket: Implement `TransportAdapter` trait and shared event model — Deliverable: trait + adapter wiring — Verify: compiler-level parity and conformance harness compile. (done 2026-02-13, commit e3b60ef78580bed6ee6c0919b43298e9d9c2fc5f, tests: `cargo test --test transport_adapter_conformance_compile -- --test-threads=1` pass)
- [x] Ticket: Build QUIC adapter path — Deliverable: connect/send/recv/close with flow-control configs — Verify: adapter integration tests for handshake and stream lifecycle. (done 2026-02-13, commit 4484a701b505f50c0130e0fe0315ae4c59590533, tests: `cargo test --test quic_adapter_integration -- --test-threads=1 && cargo test --test transport_adapter_conformance_compile -- --test-threads=1` pass)
- [x] Ticket: Build WS fallback adapter path — Deliverable: same semantic behavior as QUIC — Verify: conformance suite passes for WS. (done 2026-02-13, commit f31fc7ad26edfc07eb3739d173eb0497a985b689, tests: `cargo test --test ws_adapter_integration -- --test-threads=1 && cargo test --test transport_adapter_conformance_compile -- --test-threads=1` pass)
- [x] Ticket: Implement reconnect policy machine — Deliverable: jittered exponential backoff with max attempt cap — Verify: deterministic unit tests for backoff sequence and terminal state. (done 2026-02-13, commit d63fbd4c0aab5ed693f2beffa34081104d166dd7, tests: `cargo test reconnect::tests --lib -- --test-threads=1 && cargo test --test reconnect_storm_smoke -- --test-threads=1` pass)
- [x] Ticket: Integrate persistence write actor — Deliverable: bounded write queue and commit API — Verify: commit correctness and overflow behavior tests. (done 2026-02-13, commit 2a5715ed6089a21c6b2161c17bb9115a57a7757d, tests: `cargo test --test persistence_write_actor -- --test-threads=1` pass)
- [x] Ticket: Implement replay chunk streaming — Deliverable: bounded, cancellable replay stream API — Verify: start-to-first-byte metrics and memory-bound integration tests. (done 2026-02-13, commit e4419cdb049014f78cb615b9b877d2696cb5b73c, tests: `cargo test --test replay_chunk_streaming -- --test-threads=1 && cargo test --test persistence_write_actor -- --test-threads=1` pass)
- [x] Ticket: Add overload response mapping — Deliverable: explicit error/status mapping per boundary — Verify: overload integration tests across ingress/persistence/replay. (done 2026-02-13, commit e8c99dd6ffd4ee0e463cc1c3ac823811397e42db, tests: `cargo test --test overload_response_mapping -- --test-threads=1 && cargo test --test ingress_routing -- --test-threads=1 && cargo test --test replay_chunk_streaming -- --test-threads=1 && cargo test --test persistence_write_actor -- --test-threads=1` pass)

### Testing & Quality
- [ ] Ticket: Conformance suite for adapter parity — Deliverable: single suite run against QUIC and WS — Verify: identical outcomes for canonical command traces.
- [ ] Ticket: Packet-loss chaos tests — Deliverable: deterministic loss scenarios (e.g., 1%, 5%, burst) — Verify: no panic and successful reconnect where expected.
- [ ] Ticket: Reconnect-storm tests — Deliverable: multi-client reconnect harness — Verify: bounded retry rates and stable queue depths.
- [ ] Ticket: Persistence crash-recovery tests — Deliverable: simulated process interruption tests — Verify: committed data durability and replay consistency.
- [ ] Ticket: Replay memory bounds tests — Deliverable: large-stream replay scenario — Verify: RSS remains within phase budget.

### DevOps / Delivery
- [ ] Ticket: Add transport profile configs — Deliverable: dev/default/high-throughput settings — Verify: profile smoke tests and docs updates.
- [ ] Ticket: Wire transport/persistence metrics exporters — Deliverable: runtime metrics endpoint/dashboard feed — Verify: metrics visible in staging.
- [ ] Ticket: Add nightly chaos jobs — Deliverable: CI/nightly jobs for loss and reconnect churn — Verify: artifact retention with failure traces.

### Docs / Developer Experience
- [ ] Ticket: Write parity contract document — Deliverable: invariants and expected adapter behavior — Verify: referenced by conformance tests.
- [ ] Ticket: Publish persistence queue/backpressure table — Deliverable: capacity and overflow policy matrix — Verify: linked from runbook.
- [ ] Ticket: Operator degraded-mode runbook — Deliverable: WS fallback and EMFILE handling guidance — Verify: staged incident drill completed.

## 6) Dependencies
- On earlier phases: requires Phase 01 actor runtime, typed errors, and shutdown primitives.
- External dependencies: `quinn`, `tokio-tungstenite`, `redb`, Tokio runtime, and a packet-loss simulation environment.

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

## 11) Hand-off notes to next phase
- Defer deep decode/introspection enrichment to Phase 03.
- Preserve transport event schema and persistence replay contract for observability instrumentation.
- Avoid breaking metric names introduced here; next phase should extend, not rename.

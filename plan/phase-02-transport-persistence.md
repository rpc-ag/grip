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

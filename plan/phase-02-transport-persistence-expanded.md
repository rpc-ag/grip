# Phase 02 — Transport + Persistence (Expanded)

> Source: phase-02-transport-persistence.md
> Last expanded: 2026-02-13
> Intent: This document expands the original phase with execution details. It does not change scope.

## 0) Source Snapshot
- Canonical source is the corresponding non-expanded phase file listed in the header.
- This expanded plan is the execution source of truth and includes CTO decisions dated 2026-02-13.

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
- [x] QUIC and WS adapters implement a shared `TransportAdapter` contract and pass conformance tests.
- [x] Handshake/auth, read/write, and close semantics are consistent across adapters. (done 2026-02-16, tests: `cargo test --test quic_adapter_integration --test ws_adapter_integration --test transport_adapter_conformance_compile --test transport_adapter_parity_conformance -- --test-threads=1` pass; `bash scripts/phase02-expanded-transport-persistence-check.sh` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Persistence actor uses explicit queue capacity and deterministic overflow policy. (done 2026-02-16, tests: `cargo test --test persistence_write_actor --test persistence_queue_backpressure_table_doc --test overload_response_mapping -- --test-threads=1` pass; `bash scripts/phase02-expanded-transport-persistence-check.sh` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Replay streaming is chunked/windowed with explicit cancellation and timeout behavior. (done 2026-02-16, tests: `cargo test --test replay_chunk_streaming --test replay_memory_bounds --test replay_memory_bounds_doc -- --test-threads=1` pass; `bash scripts/phase02-expanded-transport-persistence-check.sh` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] CI includes chaos/fault test jobs for transport loss and reconnect storms.
- [x] Transport adapter loops use pooled buffer leases (no per-iteration fresh allocation in hot loop). (done 2026-02-16, tests: `cargo test --test quic_adapter_integration --test ws_adapter_integration --test buffer_reuse_soak --test transport_buffer_pool_doc -- --test-threads=1` pass; `bash scripts/phase02-expanded-transport-persistence-check.sh` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] `rkyv` + `bytecheck` is implemented for data-plane metadata schema with version gates.
- [x] Spawn instrumentation contract (`task_name`, `parent_id`) is verified for transport/persistence tasks.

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
  - Spawned tasks must include tracing fields `task_name` and `parent_id`; use `parent_id="root"` when no parent span exists.
- Persistence/migrations:
  - Storage schema baseline is a phase-entry prerequisite; if missing, deliver baseline schema migration before transport/persistence feature work proceeds.
  - Keep migrations additive; gate incompatible changes behind explicit migration step.
- Serialization and allocation:
  - Mandate `rkyv` + `bytecheck` for data-plane metadata payloads.
  - Keep control-plane payloads on `serde_json`.
  - Integrate `sharded-slab` fixed-page pool for network buffer reuse (replacement only via ADR + benchmark evidence).
- Observability:
  - Trace spans: `transport.connect`, `transport.handshake`, `persist.commit`, `replay.chunk`.
  - Metrics: reconnect counters, queue depth gauges, latency histograms, overflow rejects.
  - Debug profile includes `console-subscriber` for reconnect/task scheduling analysis (`tokio-console`).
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
- [x] Ticket: Add transport buffer pool — Deliverable: fixed-page lease API in read/write loops — Verify: fresh allocations/frame p99 is no worse than `+10%` versus pre-pool baseline. (done 2026-02-13, commit c25df6b9fdcea3865fcf781c06dd35654ce68286, tests: `cargo test --test quic_adapter_integration --test ws_adapter_integration --test transport_buffer_pool_doc --test transport_adapter_conformance_compile -- --test-threads=1` pass)
- [x] Ticket: Implement `rkyv` metadata schema — Deliverable: archived data-plane header encode/decode with versioning — Verify: compatibility + invalid payload rejection tests. (done 2026-02-13, commit c490097d014e6d685a174e559185397a99d69b40, tests: `cargo test --test rkyv_metadata_schema --test data_plane_metadata_schema_doc -- --test-threads=1 && cargo test --test transport_adapter_conformance_compile -- --test-threads=1` pass)
- [x] Ticket: Enforce spawn instrumentation helper — Deliverable: shared runtime wrapper for task spans — Verify: trace tests assert `task_name` and `parent_id`. (done 2026-02-13, commit ca9c28c6a23d0a521718e1d55895d4e3ecda0a2f, tests: `cargo test --test spawn_instrumentation --test spawn_instrumentation_doc -- --test-threads=1` pass)

### Testing & Quality
- [x] Ticket: Conformance suite for adapter parity — Deliverable: single suite run against QUIC and WS — Verify: identical outcomes for canonical command traces. (done 2026-02-13, commit 62f8e154d106327608df5891f117343e1c71c959, tests: `cargo test --test transport_adapter_parity_conformance --test transport_adapter_conformance_compile -- --test-threads=1` pass)
- [x] Ticket: Packet-loss chaos tests — Deliverable: deterministic loss scenarios (e.g., 1%, 5%, burst) — Verify: no panic and successful reconnect where expected. (done 2026-02-13, commit facd0dbc209806f1191cdce6672a4d63626ac721, tests: `cargo test --test packet_loss_chaos --test packet_loss_chaos_doc -- --test-threads=1 && cargo test --test transport_adapter_conformance_compile -- --test-threads=1` pass)
- [x] Ticket: Reconnect-storm tests — Deliverable: multi-client reconnect harness — Verify: bounded retry rates and stable queue depths. (done 2026-02-13, commit 1a9a192fc3acc35ac1fd0016d60ab213aac14080, tests: `cargo test --test reconnect_storm_multi_client --test reconnect_storm_multi_client_doc --test reconnect_storm_smoke -- --test-threads=1` pass)
- [x] Ticket: Persistence crash-recovery tests — Deliverable: simulated process interruption tests — Verify: committed data durability and replay consistency. (done 2026-02-13, commit 9d842acd36d5ccd702fad40e67fcf47b12fb6e2a, tests: `cargo test --test persistence_crash_recovery --test persistence_crash_recovery_doc --test persistence_write_actor --test replay_chunk_streaming -- --test-threads=1` pass)
- [x] Ticket: Replay memory bounds tests — Deliverable: large-stream replay scenario — Verify: RSS remains within phase budget. (done 2026-02-13, commit e6c0cec333ed523d311e1404e91c3fc9c2856b35, tests: `cargo test --test replay_memory_bounds --test replay_memory_bounds_doc --test replay_chunk_streaming -- --test-threads=1` pass)
- [x] Ticket: Buffer reuse soak test — Deliverable: long-run transport churn scenario — Verify: pool hit ratio `>=95%` and 30-minute RSS drift `<=5%`. (done 2026-02-13, commit c5c34cbf5d777772455bd090ff98d4a4246ed967, tests: `cargo test --test buffer_reuse_soak --test buffer_reuse_soak_doc --test transport_adapter_conformance_compile -- --test-threads=1 && cargo test --test quic_adapter_integration --test ws_adapter_integration -- --test-threads=1` pass)
- [x] Ticket: `rkyv` validation fuzz tests — Deliverable: malformed archive corpus checks — Verify: deterministic rejection without panic. (done 2026-02-13, commit 1574f9a3cf1706523ce4786e22f059b7a172302c, tests: `cargo test --test rkyv_metadata_schema --test rkyv_validation_fuzz --test rkyv_validation_fuzz_doc --test data_plane_metadata_schema_doc -- --test-threads=1` pass)

### DevOps / Delivery
- [x] Ticket: Add transport profile configs — Deliverable: dev/default/high-throughput settings — Verify: profile smoke tests and docs updates. (done 2026-02-13, commit d996dc6ccacd5cef7ef03c136598ffa238c3c3b8, tests: `cargo test --test transport_profile_config --test transport_profile_config_doc --test quic_adapter_integration --test ws_adapter_integration --test transport_buffer_pool_doc --test transport_adapter_conformance_compile -- --test-threads=1` pass)
- [x] Ticket: Wire transport/persistence metrics exporters — Deliverable: runtime metrics endpoint/dashboard feed — Verify: metrics visible in staging. (done 2026-02-13, commit f8317fed8cdb5ff104c383c9c327deb2ab0f7769, tests: `cargo test --test transport_persistence_metrics_exporter --test transport_persistence_metrics_exporter_doc --test persistence_write_actor --test replay_chunk_streaming --test quic_adapter_integration --test ws_adapter_integration --test transport_adapter_conformance_compile -- --test-threads=1` pass)
- [x] Ticket: Add nightly chaos jobs — Deliverable: CI/nightly jobs for loss and reconnect churn — Verify: artifact retention with failure traces. (done 2026-02-13, commit 6ed052e8b1fb6841ba617e7d0361c46c7f3d19ef, tests: `cargo test --test phase02_chaos_jobs_ci --test phase02_chaos_jobs_doc --test packet_loss_chaos --test reconnect_storm_multi_client -- --test-threads=1` pass)
- [x] Ticket: Add async-debug profile wiring — Deliverable: `console-subscriber` integration and runbook — Verify: Phase 02 engineers can inspect runtime behavior with `tokio-console`. (done 2026-02-13, commit 337b7d3080b6dd0220dc0a35c9cf7099e6d4109e, tests: `cargo test --test phase02_async_debug_profile_tooling --test async_debug_profile_tooling -- --test-threads=1 && cargo check --bin phase02-async-debug-smoke --bin grip-edge` pass)

### Docs / Developer Experience
- [x] Ticket: Write parity contract document — Deliverable: invariants and expected adapter behavior — Verify: referenced by conformance tests. (done 2026-02-13, commit 722d424a110c073aa3f9de38e8f0e965812336ec, tests: `cargo test --test transport_adapter_parity_conformance --test transport_adapter_conformance_compile -- --test-threads=1` pass)
- [x] Ticket: Publish persistence queue/backpressure table — Deliverable: capacity and overflow policy matrix — Verify: linked from runbook. (done 2026-02-13, commit 0efa636d68317206ba8124ed1bd29621fdbc5b87, tests: `cargo test --test persistence_queue_backpressure_table_doc --test persistence_write_actor --test overload_response_mapping -- --test-threads=1` pass)
- [x] Ticket: Operator degraded-mode runbook — Deliverable: WS fallback and EMFILE handling guidance — Verify: staged incident drill completed. (done 2026-02-13, commit 004310d1ed90ec3cdc144537fb0562dda63d08b3, tests: `cargo test --test operator_degraded_mode_runbook_doc --test queue_capacity_runbook_doc --test packet_loss_chaos --test reconnect_storm_multi_client --test overload_response_mapping -- --test-threads=1` pass)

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

## 9) Rollout, migration, and rollback
- Rollout steps: enable QUIC in canary, keep WS fallback on, then increase traffic share.
- Migration/backfill: bring persistence actor online in staging first and validate replay parity with baseline data.
- Rollback strategy: config-gate new adapters and persistence path, then fall back to prior stable mode; schema downgrade is not permitted during rollback windows.

## 10) Decisions (CTO, 2026-02-13)
- GA replay retention/storage baseline is fixed: `72h` or `20 GiB` per node, whichever comes first, with deterministic oldest-first eviction.
- WS fallback policy is fixed: automatic fallback after two consecutive QUIC connect failures within 60s; retry QUIC probe every 5 minutes on WS.
- Reconnect-storm release thresholds are fixed:
  - no panic/abort/OOM
  - >=99% idempotent session recovery within 60s after network recovery
  - queue saturation above 90% not sustained beyond 30s
  - token-bucket bounded retry behavior with no herd spikes
- Canary promotion/rollback thresholds are fixed:
  - promote only after minimum 24h canary with no release-blocking failures
  - roll back immediately on panic/abort/OOM, or on repeated budget breaches across two consecutive 5-minute windows
- Persistence rollback schema policy is fixed:
  - rollback uses config/feature flags only; no schema downgrade during rollback windows
  - forward-compatible reads are mandatory before production enablement
- Persistence queue backpressure thresholds are fixed:
  - soft backpressure at write-queue utilization `>80%` sustained for `10s`
  - overload reject-on-overflow at `>95%` immediate or `>90%` sustained for `30s`
- Buffer pool defaults are fixed:
  - `dev`: 4 KiB pages, 1024 count (~4 MiB)
  - `default`: 4 KiB pages, 8192 count (~32 MiB)
  - `high-throughput`: 8 KiB pages, 32768 count (~256 MiB)
- Buffer-pool acceptance thresholds are fixed (reference churn workload):
  - pool hit ratio `>= 95%`
  - fresh allocations per frame p99 no worse than `+10%` versus pre-pool baseline
  - 30-minute soak RSS drift `<= 5%`
- Default OSS `CommitPolicy` is fixed to `balanced-durable`:
  - `max_batch_items = 128`
  - `max_batch_delay = 8ms`
  - `fsync_mode = EveryBatch`

## 11) Hand-off notes to next phase
- Defer deep decode/introspection enrichment to Phase 03.
- Preserve transport event schema and persistence replay contract for observability instrumentation.
- Do not break metric names introduced here; next phase must extend, not rename.

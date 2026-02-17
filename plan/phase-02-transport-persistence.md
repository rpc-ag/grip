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
- [x] QUIC primary path is production-usable with configurable flow-control profiles. (done 2026-02-16, tests: `cargo test --test quic_adapter_integration -- --test-threads=1` pass; `bash scripts/phase02-main-transport-persistence-dod-check.sh` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] WS fallback path supports equivalent control semantics and error mapping. (done 2026-02-16, tests: `cargo test --test ws_adapter_integration --test transport_adapter_conformance_compile --test transport_adapter_parity_conformance -- --test-threads=1` pass; `bash scripts/phase02-main-transport-persistence-dod-check.sh` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Persistence/replay path uses bounded queues and deterministic overflow handling. (done 2026-02-16, tests: `cargo test --test persistence_write_actor --test replay_chunk_streaming --test replay_memory_bounds -- --test-threads=1` pass; `bash scripts/phase02-main-transport-persistence-dod-check.sh` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Replay start-to-first-byte and persistence commit latency metrics are emitted. (done 2026-02-16, tests: `cargo test --test transport_persistence_metrics_exporter --test transport_persistence_metrics_exporter_doc -- --test-threads=1` pass; `bash scripts/phase02-main-transport-persistence-dod-check.sh` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Fault-injection tests for packet loss and reconnect storms pass. (done 2026-02-16, tests: `cargo test --test packet_loss_chaos --test reconnect_storm_multi_client --test reconnect_storm_smoke -- --test-threads=1` pass; `bash scripts/phase02-main-transport-persistence-dod-check.sh` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Buffer pool is integrated in transport read/write loops (`sharded-slab` fixed-page pool; replacement only via ADR + benchmark evidence). (done 2026-02-16, tests: `cargo test --test quic_adapter_integration --test ws_adapter_integration --test buffer_reuse_soak --test transport_buffer_pool_doc -- --test-threads=1` pass; `bash scripts/phase02-main-transport-persistence-dod-check.sh` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Data-plane packet metadata path is `rkyv`-encoded and validated before access. (done 2026-02-16, tests: `cargo test --test rkyv_metadata_schema --test data_plane_metadata_schema_doc -- --test-threads=1` pass; `bash scripts/phase02-main-transport-persistence-dod-check.sh` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Behavioral conformance suite includes replayable command log + golden-trace comparison across QUIC/WS. (done 2026-02-16, tests: `cargo test --test transport_adapter_conformance_compile --test transport_adapter_parity_conformance -- --test-threads=1` pass; `bash scripts/phase02-main-transport-persistence-dod-check.sh` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] `CommitPolicy` is implemented and benchmarked against p95/p99 commit latency targets. (done 2026-02-16, tests: `cargo test --test commit_policy_benchmark --test phase02_commit_policy_benchmark_doc --test phase02_commit_policy_benchmark_runner -- --test-threads=1` pass; `bash scripts/phase02-commit-policy-benchmark-check.sh` pass; `bash scripts/phase02-main-transport-persistence-dod-check.sh` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Replay stream obeys hard cap + client window with no unbounded chunk accumulation. (done 2026-02-16, tests: `cargo test --test replay_chunk_streaming --test replay_memory_bounds --test replay_memory_bounds_doc -- --test-threads=1` pass; `bash scripts/phase02-main-transport-persistence-dod-check.sh` pass; `cargo test --all-targets -- --test-threads=1` pass)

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
  - Bounded semaphore around reconnect attempts and CPU-heavy serialization/deserialization paths; this control is mandatory for profiled hot paths.
  - Enforce handshake/auth timeouts and per-operation deadlines.
  - Every spawned transport/persistence task includes tracing span fields `task_name` and `parent_id`; use `parent_id="root"` when no parent span exists.
- **Persistence approach**
  - Use redb-owned write actor pattern with serialized writes and explicit backpressure.
  - Define schema ownership and migration discipline before broad feature expansion.
  - Define commit batching policy struct:
    - `max_batch_items`
    - `max_batch_delay`
    - `fsync_mode`
  - Apply soft backpressure when write-queue utilization is `>80%` sustained for `10s`; escalate to overload rejection at `>95%` immediate or `>90%` sustained for `30s`.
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
- [x] Implement QUIC transport adapter — operational connect/send/receive path (backend engineer) — include flow-control profile config. (done 2026-02-16, tests: `cargo test --test quic_adapter_integration --test transport_profile_config --test transport_profile_config_doc --test transport_handshake_auth_timeouts -- --test-threads=1` pass; `bash scripts/phase02-transport-engineering-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Implement WS fallback adapter — parity control-plane behavior (backend engineer) — align protocol semantics with QUIC path. (done 2026-02-16, tests: `cargo test --test ws_adapter_integration --test transport_profile_config --test transport_profile_config_doc --test transport_handshake_auth_timeouts -- --test-threads=1` pass; `bash scripts/phase02-transport-engineering-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Create shared transport conformance harness — protocol-semantic parity checks (backend engineer) — one suite, two adapters. (done 2026-02-16, tests: `cargo test --test transport_adapter_conformance_compile --test transport_adapter_parity_conformance -- --test-threads=1` pass; `bash scripts/phase02-transport-engineering-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Add deterministic trace parity layer — transport-agnostic event capture + golden trace compare (backend engineer). (done 2026-02-16, tests: `cargo test --test transport_adapter_parity_conformance --test phase02_transport_golden_trace_doc -- --test-threads=1` pass; `bash scripts/phase02-transport-engineering-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Add reconnect state machine policies — jittered exponential backoff with cap (backend engineer) — include partition handling. (done 2026-02-16, tests: `cargo test reconnect::tests --lib -- --test-threads=1` pass; `cargo test --test reconnect_storm_smoke --test reconnect_storm_multi_client --test reconnect_storm_multi_client_doc -- --test-threads=1` pass; `bash scripts/phase02-transport-engineering-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Implement persistence actor integration — write/read APIs and bounded queue contracts (backend engineer). (done 2026-02-16, tests: `cargo test --test persistence_write_actor --test replay_chunk_streaming --test overload_response_mapping --test persistence_queue_backpressure_table_doc --test phase02_persistence_replay_overload_core_doc --test phase02_persistence_replay_overload_core_runner -- --test-threads=1` pass; `bash scripts/phase02-persistence-replay-overload-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Implement replay chunk streaming — windowed async streaming API (backend engineer) — backpressure-aware. (done 2026-02-16, tests: `cargo test --test replay_chunk_streaming --test persistence_write_actor --test phase02_persistence_replay_overload_core_doc --test phase02_persistence_replay_overload_core_runner -- --test-threads=1` pass; `bash scripts/phase02-persistence-replay-overload-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Implement overload response mapping by boundary — explicit errors/status codes (backend engineer). (done 2026-02-16, tests: `cargo test --test overload_response_mapping --test persistence_write_actor --test replay_chunk_streaming --test persistence_queue_backpressure_table_doc --test phase02_persistence_replay_overload_core_doc --test phase02_persistence_replay_overload_core_runner -- --test-threads=1` pass; `bash scripts/phase02-persistence-replay-overload-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Integrate transport buffer pool abstraction — fixed-page lease/reuse API in read/write loops (backend engineer). (done 2026-02-17, tests: `cargo test transport::buffer_pool::tests --lib -- --test-threads=1` pass; `cargo test --test quic_adapter_integration --test ws_adapter_integration --test transport_buffer_pool_doc -- --test-threads=1` pass; `bash scripts/phase02-transport-persistence-infra-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Implement `rkyv` schema for data-plane metadata — encode/decode + version gate (backend engineer). (done 2026-02-17, tests: `cargo test --test rkyv_metadata_schema --test rkyv_validation_fuzz --test data_plane_metadata_schema_doc -- --test-threads=1` pass; `bash scripts/phase02-transport-persistence-infra-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Implement persistence `CommitPolicy` — batch sizing, latency budget, fsync mode (backend engineer). (done 2026-02-17, tests: `cargo test --test commit_policy_benchmark --test phase02_commit_policy_benchmark_doc --test phase02_commit_policy_benchmark_runner --test persistence_write_actor -- --test-threads=1` pass; `bash scripts/phase02-transport-persistence-infra-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Implement replay cap enforcement — max replay length + sliding-window enforcement (backend engineer). (done 2026-02-17, tests: `cargo test --test phase02_replay_cap_enforcement --test phase02_replay_cap_operations_doc --test replay_chunk_streaming -- --test-threads=1` pass; `bash scripts/phase02-transport-persistence-infra-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Add spawn instrumentation guard (wrapper/macro) to enforce `task_name` + `parent_id` spans (backend engineer). (done 2026-02-17, tests: `cargo test --test spawn_instrumentation --test spawn_instrumentation_doc -- --test-threads=1` pass; `bash scripts/phase02-transport-persistence-infra-core-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)

### Testing & Quality
- [x] Add integration tests for QUIC and WS handshake/auth timeout handling (test engineer). (done 2026-02-16, tests: `cargo test --test transport_handshake_auth_timeouts --test phase02_handshake_auth_timeout_doc --test phase02_handshake_auth_timeout_runner --test quic_adapter_integration --test ws_adapter_integration -- --test-threads=1` pass; `bash scripts/phase02-handshake-auth-timeout-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Add packet-loss simulation tests — transport resiliency assertions (test engineer). (done 2026-02-16, tests: `cargo test --test packet_loss_chaos --test packet_loss_chaos_doc -- --test-threads=1` pass; `bash scripts/phase02-resilience-regression-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Add reconnect-storm tests — bounded retry + herd-avoidance behavior (test engineer). (done 2026-02-16, tests: `cargo test --test reconnect_storm_multi_client --test reconnect_storm_multi_client_doc -- --test-threads=1` pass; `bash scripts/phase02-resilience-regression-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Add persistence crash-recovery and replay correctness tests (test engineer). (done 2026-02-16, tests: `cargo test --test persistence_crash_recovery --test persistence_crash_recovery_doc -- --test-threads=1` pass; `bash scripts/phase02-resilience-regression-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Add memory-bound replay tests — ensure no unbounded buffering (test engineer). (done 2026-02-16, tests: `cargo test --test replay_memory_bounds --test replay_memory_bounds_doc -- --test-threads=1` pass; `bash scripts/phase02-resilience-regression-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Add allocator-churn regression tests for reconnect/load storms — pooled buffer reuse expected (test engineer). (done 2026-02-16, tests: `cargo test --test buffer_reuse_soak --test buffer_reuse_soak_doc -- --test-threads=1` pass; `bash scripts/phase02-resilience-regression-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Add `rkyv` compatibility/validation tests — corrupted/unsupported metadata is rejected deterministically (test engineer). (done 2026-02-16, tests: `cargo test --test rkyv_metadata_schema --test rkyv_validation_fuzz --test rkyv_validation_fuzz_doc -- --test-threads=1` pass; `bash scripts/phase02-resilience-regression-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Add deterministic golden-trace conformance tests — QUIC and WS traces must match for canonical logs (test engineer). (done 2026-02-16, tests: `cargo test --test transport_adapter_parity_conformance --test transport_adapter_conformance_compile --test phase02_transport_golden_trace_doc -- --test-threads=1` pass; `bash scripts/phase02-resilience-regression-check.sh` pass; `cargo fmt --all` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Add commit-policy benchmarks/tests — verify throughput and commit p95/p99 against policy variants (test engineer). (done 2026-02-16, tests: `cargo test --test commit_policy_benchmark -- --test-threads=1` pass; `bash scripts/phase02-seeded-chaos-check.sh` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Add replay-cap tests — enforce max replay length and client-window adherence (test engineer). (done 2026-02-16, tests: `cargo test --test phase02_replay_cap_enforcement --test phase02_replay_cap_operations_doc -- --test-threads=1` pass; `bash scripts/phase02-seeded-chaos-check.sh` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Add data-plane version migration tests — compatibility matrix and unsupported-version reject path (test engineer). (done 2026-02-16, tests: `cargo test --test phase02_data_plane_version_migration --test phase02_data_plane_version_migration_doc --test data_plane_metadata_schema_doc -- --test-threads=1` pass; `bash scripts/phase02-seeded-chaos-check.sh` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Add seeded chaos tests for transport/persistence faults — deterministic delay/drop/reset/slow-storage scenarios (test engineer). (done 2026-02-16, tests: `PHASE02_CHAOS_SEED=20260216 cargo test --test phase02_seeded_transport_persistence_chaos --test phase02_seeded_chaos_doc --test phase02_seeded_chaos_runner -- --test-threads=1` pass; `bash scripts/phase02-seeded-chaos-check.sh` pass; `cargo test --all-targets -- --test-threads=1` pass)

### DevOps / Delivery
- [x] Add environment-configured transport profiles — dev/default/high-throughput (platform engineer). (done 2026-02-16, tests: `cargo test --test transport_profile_config --test transport_profile_config_doc -- --test-threads=1` pass; `bash scripts/phase02-platform-delivery-closure-check.sh` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Add metrics exporter wiring for transport and persistence KPIs (platform engineer). (done 2026-02-16, tests: `cargo test --test transport_persistence_metrics_exporter --test transport_persistence_metrics_exporter_doc -- --test-threads=1` pass; `bash scripts/phase02-platform-delivery-closure-check.sh` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Add chaos-test CI/nightly job hooks for packet loss and reconnect churn (platform engineer). (done 2026-02-16, tests: `cargo test --test phase02_chaos_jobs_ci --test phase02_chaos_jobs_doc -- --test-threads=1` pass; `bash scripts/phase02-chaos-profile-check.sh` pass; `bash scripts/phase02-platform-delivery-closure-check.sh` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Add debug profile for async runtime inspection — `console-subscriber` wiring for Phase 02 reliability work (platform engineer). (done 2026-02-16, tests: `cargo test --test phase02_async_debug_profile_tooling -- --test-threads=1` pass; `bash scripts/phase02-platform-delivery-closure-check.sh` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Add deterministic chaos profile runner in CI/nightly with seed capture/replay (platform engineer). (done 2026-02-16, tests: `cargo test --test phase02_chaos_profile_runner --test packet_loss_chaos --test reconnect_storm_multi_client -- --test-threads=1` pass; `bash scripts/phase02-chaos-profile-check.sh` pass; `bash scripts/phase02-platform-delivery-closure-check.sh` pass; `cargo test --all-targets -- --test-threads=1` pass)

### Documentation
- [x] Document transport parity contract and protocol invariants (tech lead). (done 2026-02-16, tests: `cargo test --test transport_adapter_parity_conformance -- --test-threads=1` pass; `bash scripts/phase02-documentation-closure-check.sh` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Document golden-trace conformance method and accepted diff policy (tech lead). (done 2026-02-16, tests: `cargo test --test phase02_transport_golden_trace_doc --test transport_adapter_parity_conformance -- --test-threads=1` pass; `bash scripts/phase02-documentation-closure-check.sh` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Document persistence queue capacities and overload policies (tech lead). (done 2026-02-16, tests: `cargo test --test persistence_queue_backpressure_table_doc -- --test-threads=1` pass; `bash scripts/phase02-documentation-closure-check.sh` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Document `CommitPolicy` options and tuning guidance (tech lead). (done 2026-02-16, tests: `cargo test --test phase02_commit_policy_benchmark_doc -- --test-threads=1` pass; `bash scripts/phase02-documentation-closure-check.sh` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Document replay cap defaults and operational impact (tech lead). (done 2026-02-16, tests: `cargo test --test phase02_replay_cap_operations_doc -- --test-threads=1` pass; `bash scripts/phase02-documentation-closure-check.sh` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Write operator guidance for degraded mode (e.g., WS fallback active, EMFILE handling) (tech lead). (done 2026-02-16, tests: `cargo test --test operator_degraded_mode_runbook_doc -- --test-threads=1` pass; `bash scripts/phase02-documentation-closure-check.sh` pass; `cargo test --all-targets -- --test-threads=1` pass)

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

## Rollout / migration plan
- Roll out QUIC path first in canary profile; keep WS fallback enabled.
- Enable persistence actor in staged environments with replay validation checks.
- Add runtime feature flags for fallback behavior and backpressure policy tuning.
- Rollback strategy: disable new adapters/paths via config and retain prior stable transport mode.

## Decisions (CTO, 2026-02-13)
- Replay retention/storage GA baseline: `72h` retention or `20 GiB` per node (whichever comes first), with deterministic oldest-first eviction.
- QUIC-to-WS fallback is automatic by default:
  - Activate fallback after two consecutive QUIC connect failures within 60s.
  - Retry QUIC probe every 5 minutes while on WS.
- Reconnect-storm pass/fail thresholds are release-blocking:
  - No panic/abort/OOM.
  - At least 99% of idempotent sessions recover within 60s after network recovery.
  - Queue saturation above 90% does not persist longer than 30s continuously.
  - Retry rates remain bounded by configured token bucket (no herd spikes).
- Canary promotion/rollback thresholds are fixed:
  - Promote only after minimum 24h canary with no release-blocking failures.
  - Roll back immediately on panic/abort/OOM, or on repeated budget breaches across two consecutive 5-minute windows.
- Persistence rollback schema policy is fixed:
  - Rollback uses config/feature flags only; no schema downgrade is permitted during rollback windows.
  - Forward-compatible reads are mandatory before production enablement.
- Persistence queue backpressure thresholds are fixed:
  - soft backpressure at write-queue utilization `>80%` sustained for `10s`
  - overload reject-on-overflow at `>95%` immediate or `>90%` sustained for `30s`
- Fixed-page buffer defaults are fixed:

| Profile | Page size | Page count | Approx pool size |
|---|---:|---:|---:|
| `dev` | 4 KiB | 1024 | 4 MiB |
| `default` | 4 KiB | 8192 | 32 MiB |
| `high-throughput` | 8 KiB | 32768 | 256 MiB |

- Buffer-pool acceptance thresholds are fixed (reference churn workload):
  - pool hit ratio must be `>= 95%`
  - fresh allocations per frame p99 must be no worse than `+10%` versus pre-pool baseline
  - 30-minute soak RSS drift must remain within `<= 5%`

- Default OSS `CommitPolicy` is `balanced-durable`:
  - `max_batch_items = 128`
  - `max_batch_delay = 8ms`
  - `fsync_mode = EveryBatch`

## Notes for future phases
- Defer full reflection/decode and protocol-introspection enrichment to Phase 03.
- Defer CI integration of fuzz/property suites to Phase 03 hardening.

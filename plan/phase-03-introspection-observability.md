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
- Async task traces are complete: each spawned task carries `task_name` and `parent_id`; use `parent_id="root"` when no parent span exists.
- Metrics cardinality is policy-enforced in code (no user-controlled dynamic labels).
- Latency budget attribution is available (queue wait, processing, I/O, persistence wait, backoff wait).
- Introspection execution remains inside explicit CPU/memory/concurrency budgets.
- Runtime self-protection guard transitions system to degraded mode under sustained saturation/memory/fd pressure.

### Definition of Done
- [x] Introspection worker path is bounded, timeout-protected, and failure-isolated. (done 2026-02-16, tests: `cargo test --test introspection_execution_guards --test introspection_execution_guards_doc --test phase03_introspection_budget_guards --test phase03_introspection_budget_guards_doc --test phase03_introspection_budget_guards_runner --test introspection_failure_isolation --test introspection_failure_isolation_doc -- --test-threads=1` pass; `bash scripts/phase03-introspection-budget-guards-check.sh` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Structured JSON logs and distributed tracing are enabled in production profile. (done 2026-02-16, tests: `cargo test --test tracing_subscriber_profiles --test tracing_subscriber_profiles_doc -- --test-threads=1` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Metrics coverage includes queue depths, drop counts, retries, and latency histograms. (done 2026-02-16, tests: `cargo test --test transport_persistence_metrics_exporter --test metrics_schema_snapshot --test phase03_latency_attribution --test phase03_telemetry_schema_doc -- --test-threads=1` pass; `bash scripts/phase03-metrics-latency-check.sh` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] `proptest` suites and parser fuzz targets are integrated into automated pipelines. (done 2026-02-16, tests: `cargo test --test protocol_state_invariants_proptest --test protocol_state_invariants_proptest_doc --test parser_fuzz_targets_manifest --test parser_fuzz_targets_doc --test phase03_parser_fuzz_runner --test phase03_property_fuzz_ci --test phase03_property_fuzz_doc -- --test-threads=1` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Budget gate reports are generated and reviewed for release decision. (done 2026-02-16, tests: `cargo test --test phase03_release_gate_workflow --test phase03_release_gate_workflow_doc --test phase03_release_gate_review_runner --test phase03_release_gate_review_doc -- --test-threads=1` pass; `PHASE03_BUDGET_SCALE=1 PHASE03_BUDGET_HARD_LIMIT_MIB=256 PHASE03_BUDGET_REPORT_PATH=ci-artifacts/phase03-release-gate-review/phase03-budget-gate-report.md PHASE03_REVIEW_REPORT_PATH=ci-artifacts/phase03-release-gate-review/phase03-release-gate-review.md PHASE03_REVIEW_ENGINEERING_REVIEWER=engineering-oncall PHASE03_REVIEW_OPS_REVIEWER=ops-oncall bash scripts/phase03-release-gate-review.sh` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Local/dev tracing profile supports pretty output and `tokio-console` for actor/runtime debugging. (done 2026-02-16, tests: `cargo test --test tracing_subscriber_profiles --test tracing_subscriber_profiles_doc --test phase03_async_debug_runbook --test phase03_async_debug_onboarding_dry_run_runner -- --test-threads=1` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] `bolero` scenarios are integrated for stateful/property fuzz workflows. (done 2026-02-16, tests: `cargo test --test phase03_bolero_scenarios_layout --test phase03_bolero_scenarios_runner --test phase03_bolero_scenarios_doc -- --test-threads=1` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Metrics emission uses allowlisted labels via wrapper/macro linting. (done 2026-02-16, tests: `cargo test --test phase03_metric_label_policy --test phase03_latency_attribution --test phase03_metrics_latency_docs --test phase03_metrics_latency_runner -- --test-threads=1` pass; `bash scripts/phase03-metrics-latency-check.sh` pass)
- [x] Structured internal event ring buffer is implemented and exported on degraded/fatal transitions. (done 2026-02-16, tests: `cargo test --test phase03_introspection_resilience --test phase03_introspection_resilience_runner --test phase03_introspection_resilience_doc -- --test-threads=1` pass; `bash scripts/phase03-introspection-resilience-check.sh` pass)
- [x] Deterministic chaos mode (seeded) is available for observability stress validation. (done 2026-02-16, tests: `cargo test --test phase03_introspection_resilience --test phase03_introspection_resilience_runner --test phase03_introspection_resilience_doc -- --test-threads=1` pass; `bash scripts/phase03-introspection-resilience-check.sh` pass)
- [x] Runtime self-protection guard is implemented and validated in overload scenarios. (done 2026-02-16, tests: `cargo test --test phase03_introspection_resilience --test phase03_introspection_resilience_runner --test phase03_introspection_resilience_doc -- --test-threads=1` pass; `bash scripts/phase03-introspection-resilience-check.sh` pass)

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
  - Classify decode/introspection failures as non-fatal to core transport by default; on failure, enter degraded mode and emit classed metrics/logs.
  - Treat only process-safety failures (panic/abort/OOM) as runtime-fatal; these are release-blocking.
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
- [x] Implement reflection cache and lookup workflow — bounded cache with TTL/cap policy (backend engineer). (done 2026-02-16, tests: `cargo test --test reflection_cache --test reflection_cache_doc -- --test-threads=1` pass)
- [x] Implement protocol-aware decode pipeline — typed decode artifacts and error classes (backend engineer). (done 2026-02-16, tests: `cargo test --test typed_decode_pipeline --test typed_decode_pipeline_doc -- --test-threads=1` pass)
- [x] Add timeout/cancellation wrappers around introspection/decode operations (backend engineer). (done 2026-02-16, tests: `cargo test --test introspection_execution_guards --test introspection_execution_guards_doc --test phase03_introspection_budget_guards --test phase03_introspection_budget_guards_doc --test phase03_introspection_budget_guards_runner -- --test-threads=1` pass)
- [x] Instrument tracing spans at transport, decode, persistence, and replay boundaries (backend engineer). (done 2026-02-16, tests: `cargo test --test tracing_boundary_spans --test tracing_boundary_spans_doc -- --test-threads=1` pass)
- [x] Add metrics emission for latency histograms and queue/drop counters (backend engineer). (done 2026-02-16, tests: `cargo test --test transport_persistence_metrics_exporter --test metrics_schema_snapshot --test phase03_latency_attribution -- --test-threads=1` pass; `bash scripts/phase03-metrics-latency-check.sh` pass)
- [x] Create observability schema module — canonical metric/log field definitions (backend engineer). (done 2026-02-16, tests: `cargo test --test metrics_schema_snapshot --test introspection_metrics_schema_exporter_doc -- --test-threads=1` pass)
- [x] Add subscriber profile wiring — production JSON vs local pretty + debug console only in `debug` profile or explicit opt-in (backend engineer). (done 2026-02-16, tests: `cargo test --test tracing_subscriber_profiles --test tracing_subscriber_profiles_doc --test phase03_async_debug_runbook --test phase03_async_debug_onboarding_dry_run_runner -- --test-threads=1` pass)
- [x] Enforce spawn instrumentation contract in shared runtime helpers (`task_name`, `parent_id`) (backend engineer). (done 2026-02-16, tests: `cargo test --test spawn_instrumentation --test spawn_instrumentation_doc -- --test-threads=1` pass)
- [x] Implement metrics label policy wrappers/macros — allowlist enforcement and dynamic-label blocking (backend engineer). (done 2026-02-16, tests: `cargo test --test phase03_metric_label_policy --test phase03_latency_attribution --test phase03_metrics_latency_docs --test phase03_metrics_latency_runner -- --test-threads=1` pass; `bash scripts/phase03-metrics-latency-check.sh` pass)
- [x] Implement latency attribution metrics pipeline — queue/process/I-O/persistence/backoff histograms (backend engineer). (done 2026-02-16, tests: `cargo test --test phase03_metric_label_policy --test phase03_latency_attribution --test phase03_metrics_latency_docs --test phase03_metrics_latency_runner -- --test-threads=1` pass; `bash scripts/phase03-metrics-latency-check.sh` pass)
- [x] Implement introspection budget guards — cpu/memory/concurrency enforcement in worker runtime (backend engineer). (done 2026-02-16, tests: `cargo test --test introspection_execution_guards --test introspection_execution_guards_doc --test phase03_introspection_budget_guards --test phase03_introspection_budget_guards_doc --test phase03_introspection_budget_guards_runner -- --test-threads=1` pass; `bash scripts/phase03-introspection-budget-guards-check.sh` pass)
- [x] Implement structured internal event ring buffer — bounded event log with export on failure/degrade (backend engineer). (done 2026-02-16, tests: `cargo test --test phase03_introspection_resilience --test phase03_introspection_resilience_runner --test phase03_introspection_resilience_doc -- --test-threads=1` pass; `bash scripts/phase03-introspection-resilience-check.sh` pass)
- [x] Add deterministic chaos mode hooks — seeded delay/drop/reset/slow-storage injection points (backend engineer). (done 2026-02-16, tests: `cargo test --test phase03_introspection_resilience --test phase03_introspection_resilience_runner --test phase03_introspection_resilience_doc -- --test-threads=1` pass; `bash scripts/phase03-introspection-resilience-check.sh` pass)
- [x] Implement runtime self-protection controller — threshold monitoring + degraded mode transition logic (backend engineer). (done 2026-02-16, tests: `cargo test --test phase03_introspection_resilience --test phase03_introspection_resilience_runner --test phase03_introspection_resilience_doc -- --test-threads=1` pass; `bash scripts/phase03-introspection-resilience-check.sh` pass)

### Testing & Quality
- [x] Add `proptest` suites for state transitions and protocol round-trip invariants (test engineer). (done 2026-02-16, tests: `cargo test --test protocol_state_invariants_proptest --test protocol_state_invariants_proptest_doc -- --test-threads=1` pass)
- [x] Add fuzz targets for packet parsing and archived payload validation (test engineer). (done 2026-02-16, tests: `cargo test --test parser_fuzz_targets_manifest --test parser_fuzz_targets_doc --test phase03_parser_fuzz_runner -- --test-threads=1` pass)
- [x] Add decode pipeline integration tests with malformed/oversized inputs (test engineer). (done 2026-02-16, tests: `cargo test --test typed_decode_pipeline --test typed_decode_pipeline_doc -- --test-threads=1` pass)
- [x] Add load test scenarios for p99 latency + memory budget verification (test engineer). (done 2026-02-16, tests: `cargo test --test phase03_budget_gate_load --test phase03_budget_gate_load_doc --test phase03_budget_gate_load_runner -- --test-threads=1` pass; `bash scripts/phase03-budget-gate-load.sh` pass)
- [x] Add regression tests ensuring introspection failure does not crash data-plane flow (test engineer). (done 2026-02-16, tests: `cargo test --test introspection_failure_isolation --test introspection_failure_isolation_doc -- --test-threads=1` pass)
- [x] Add `bolero` model/scenario tests for protocol and state-machine invariants (test engineer). (done 2026-02-16, tests: `cargo test --test phase03_bolero_scenarios_layout --test phase03_bolero_scenarios_runner --test phase03_bolero_scenarios_doc -- --test-threads=1` pass)
- [x] Add tracing profile integration tests (prod JSON and local pretty/console) (test engineer). (done 2026-02-16, tests: `cargo test --test tracing_subscriber_profiles --test tracing_subscriber_profiles_doc -- --test-threads=1` pass)
- [x] Add metric cardinality policy tests — dynamic/user labels must be rejected at compile/runtime policy boundary (test engineer). (done 2026-02-16, tests: `cargo test --test phase03_metric_label_policy --test phase03_latency_attribution --test phase03_metrics_latency_docs --test phase03_metrics_latency_runner -- --test-threads=1` pass; `bash scripts/phase03-metrics-latency-check.sh` pass)
- [x] Add latency attribution integrity tests — end-to-end checks for decomposition histogram emission (test engineer). (done 2026-02-16, tests: `cargo test --test phase03_metric_label_policy --test phase03_latency_attribution --test phase03_metrics_latency_docs --test phase03_metrics_latency_runner -- --test-threads=1` pass; `bash scripts/phase03-metrics-latency-check.sh` pass)
- [x] Add introspection budget enforcement tests — workload cannot exceed configured cpu/memory/concurrency ceilings (test engineer). (done 2026-02-16, tests: `cargo test --test introspection_execution_guards --test introspection_execution_guards_doc --test phase03_introspection_budget_guards --test phase03_introspection_budget_guards_doc --test phase03_introspection_budget_guards_runner -- --test-threads=1` pass; `bash scripts/phase03-introspection-budget-guards-check.sh` pass)
- [x] Add seeded chaos reproducibility tests — same seed produces same injected-fault timeline (test engineer). (done 2026-02-16, tests: `cargo test --test phase03_introspection_resilience --test phase03_introspection_resilience_runner --test phase03_introspection_resilience_doc -- --test-threads=1` pass; `bash scripts/phase03-introspection-resilience-check.sh` pass)
- [x] Add internal event-log correctness tests — ring buffer ordering, bounds, and export behavior (test engineer). (done 2026-02-16, tests: `cargo test --test phase03_introspection_resilience --test phase03_introspection_resilience_runner --test phase03_introspection_resilience_doc -- --test-threads=1` pass; `bash scripts/phase03-introspection-resilience-check.sh` pass)
- [x] Add runtime self-protection tests — overload triggers admission control + degraded signaling before collapse (test engineer). (done 2026-02-16, tests: `cargo test --test phase03_introspection_resilience --test phase03_introspection_resilience_runner --test phase03_introspection_resilience_doc -- --test-threads=1` pass; `bash scripts/phase03-introspection-resilience-check.sh` pass)

### DevOps / Delivery
- [x] Integrate `proptest` and fuzz jobs (CI/nightly split) with artifact retention (platform engineer). (done 2026-02-16, tests: `cargo test --test phase03_property_fuzz_ci --test phase03_property_fuzz_doc -- --test-threads=1` pass)
- [x] Deploy dashboards and alert rules for key latencies and degradation signals (platform engineer). (done 2026-02-16, tests: `cargo test --test phase03_observability_dashboards_alerts --test phase03_observability_dashboards_alerts_doc --test phase03_alert_fire_drill --test phase03_alert_fire_drill_runner -- --test-threads=1` pass; `bash scripts/phase03-synthetic-alert-drill.sh` pass)
- [x] Add release gate automation that evaluates latency/memory thresholds (platform engineer). (done 2026-02-16, tests: `cargo test --test phase03_release_gate_workflow --test phase03_release_gate_workflow_doc --test phase03_release_gate_block_drill_runner -- --test-threads=1` pass; `bash scripts/phase03-release-gate-block-drill.sh` pass)
- [x] Add local debug profile docs/tooling for `tokio-console` attachment (platform engineer). (done 2026-02-16, tests: `cargo test --test phase03_async_debug_runbook --test phase03_async_debug_onboarding_dry_run_runner -- --test-threads=1` pass; `bash scripts/phase03-async-debug-onboarding-dry-run.sh` pass)
- [x] Add chaos profile execution pipeline (seeded) in nightly reliability jobs (platform engineer). (done 2026-02-16, tests: `cargo test --test phase03_chaos_profile_jobs_ci --test phase03_chaos_profile_jobs_doc --test phase03_introspection_resilience_runner -- --test-threads=1` pass; `ARTIFACT_DIR=ci-artifacts/phase03-chaos-profile-local PHASE03_RESILIENCE_CHAOS_SEED=20260216 bash scripts/phase03-introspection-resilience-check.sh` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Add runtime self-protection dashboards/alerts (queue saturation, memory, fd thresholds) (platform engineer). (done 2026-02-16, tests: `cargo test --test phase03_observability_dashboards_alerts --test phase03_observability_dashboards_alerts_doc --test phase03_alert_fire_drill --test phase03_alert_fire_drill_runner -- --test-threads=1` pass; `bash scripts/phase03-synthetic-alert-drill.sh` pass; `cargo test --all-targets -- --test-threads=1` pass)

### Documentation
- [x] Document telemetry schema and cardinality rules (tech lead). (done 2026-02-16, tests: `cargo test --test phase03_telemetry_schema_doc -- --test-threads=1` pass)
- [x] Document metrics label policy and forbidden-label classes (tech lead). (done 2026-02-16, tests: `cargo test --test phase03_metrics_latency_docs -- --test-threads=1` pass)
- [x] Document latency attribution model and p99 triage workflow (tech lead). (done 2026-02-16, tests: `cargo test --test phase03_metrics_latency_docs -- --test-threads=1` pass)
- [x] Publish runbook for interpreting degraded introspection states (tech lead). (done 2026-02-16, tests: `cargo test --test phase03_degraded_introspection_runbook --test phase03_degraded_introspection_oncall_dry_run_runner --test introspection_failure_isolation --test introspection_failure_isolation_doc --test phase03_alert_fire_drill -- --test-threads=1` pass; `bash scripts/phase03-degraded-introspection-oncall-dry-run.sh` pass)
- [x] Publish deterministic chaos usage guide (seed management + replay workflow) (tech lead). (done 2026-02-16, tests: `cargo test --test phase03_introspection_resilience_doc -- --test-threads=1` pass)
- [x] Publish runtime self-protection runbook (thresholds, actions, recovery procedures) (tech lead). (done 2026-02-16, tests: `cargo test --test phase03_introspection_resilience_doc -- --test-threads=1` pass)
- [x] Document fuzz/property-test ownership and triage process (tech lead). (done 2026-02-16, tests: `cargo test --test phase03_fuzz_property_ownership_doc -- --test-threads=1` pass)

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

## Rollout / migration plan
- Introduce observability schema versioning to avoid dashboard breakage.
- Stage introspection features behind feature flags until performance budgets pass.
- Roll forward with canary thresholds; rollback by disabling introspection-heavy features while preserving core transport.

## Decisions (CTO, 2026-02-13)
- Release-blocking p99 latency thresholds are fixed:
  - stream open p99 <= 150ms
  - frame decode p99 <= 8ms
  - persistence commit p99 <= 30ms
  - replay first-byte p99 <= 200ms
- Release-blocking memory thresholds are fixed:
  - steady-state RSS <= 70% of configured hard limit under reference load
  - RSS may not exceed 85% of hard limit for longer than 60s
  - any OOM or unbounded-growth pattern blocks release
- Fuzz split is fixed:
  - CI: parser smoke fuzz, archived metadata validator fuzz, state-transition/property smoke suites
  - Nightly: extended corpus fuzz, long-run mutational fuzz, replay/decode adversarial scenarios
- GA observability minimum is fixed:
  - dashboards for the four required latency histograms, queue saturation, error-rate by class, degraded-mode state
  - alerts for latency budget breach, sustained queue saturation, memory threshold breach, degraded-mode entry
- Canary promotion/rollback thresholds are fixed:
  - promote only after minimum 24h canary with no release-blocking latency/memory breaches
  - degraded-mode entry during canary is rollback-triggering unless tied to an approved chaos experiment
- Introspection failure semantics are fixed:
  - decode/introspection failures must not terminate core transport flow
  - on failure, set degraded mode and emit classed error metric/log event
  - only panic/abort/OOM are runtime-fatal and release-blocking
- `tokio-console` is disabled in default `dev` profile; enable only in explicit `debug` profile or explicit opt-in.
- OSS introspection isolation defaults are fixed:
  - CPU cap 15%
  - memory cap 256 MiB
  - concurrency cap 4

## Notes for future phases
- Defer post-GA optimizations (e.g., selective unsafe micro-optimizations) until profiling proves bottlenecks.
- Defer non-operational analytics enhancements to product roadmap after production hardening.

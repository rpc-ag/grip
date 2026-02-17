# Phase 03 — Introspection + Observability (Expanded)

> Source: phase-03-introspection-observability.md
> Last expanded: 2026-02-13
> Intent: This document expands the original phase with execution details. It does not change scope.

## 0) Source Snapshot
- Canonical source is the corresponding non-expanded phase file listed in the header.
- This expanded plan is the execution source of truth and includes CTO decisions dated 2026-02-13.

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
- Production runs JSON-structured telemetry while local/dev runs pretty logs; runtime console is enabled only in `debug` profile or explicit opt-in.
- Spawned task traces include `task_name` and `parent_id` consistently across services.

### Definition of Done
- [x] Introspection path has queue/concurrency/timeouts with deterministic overload/failure behavior. (done 2026-02-16, tests: `cargo test --test introspection_execution_guards --test introspection_execution_guards_doc --test phase03_introspection_budget_guards --test phase03_introspection_budget_guards_doc --test phase03_introspection_budget_guards_runner --test introspection_failure_isolation --test introspection_failure_isolation_doc -- --test-threads=1` pass; `bash scripts/phase03-introspection-budget-guards-check.sh` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Structured logs are JSON and include correlation fields while redacting sensitive data. (done 2026-02-16, tests: `cargo test --test tracing_subscriber_profiles --test tracing_subscriber_profiles_doc -- --test-threads=1` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Metrics/tracing schema is versioned and documented.
- [x] Property tests and fuzz targets are wired into CI/nightly with ownership and triage process.
- [x] Release gate report is generated and reviewed by engineering + ops. (done 2026-02-16, tests: `cargo test --test phase03_release_gate_workflow --test phase03_release_gate_workflow_doc --test phase03_release_gate_review_runner --test phase03_release_gate_review_doc -- --test-threads=1` pass; `PHASE03_BUDGET_SCALE=1 PHASE03_BUDGET_HARD_LIMIT_MIB=256 PHASE03_BUDGET_REPORT_PATH=ci-artifacts/phase03-release-gate-review/phase03-budget-gate-report.md PHASE03_REVIEW_REPORT_PATH=ci-artifacts/phase03-release-gate-review/phase03-release-gate-review.md PHASE03_REVIEW_ENGINEERING_REVIEWER=engineering-oncall PHASE03_REVIEW_OPS_REVIEWER=ops-oncall bash scripts/phase03-release-gate-review.sh` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] `tracing-subscriber` profile split is implemented (prod JSON, local pretty).
- [x] `console-subscriber`/`tokio-console` is available for local actor/task debugging.
- [x] `bolero` scenarios cover stateful protocol/property fuzz paths. (done 2026-02-16, tests: `cargo test --test phase03_bolero_scenarios_layout --test phase03_bolero_scenarios_runner --test phase03_bolero_scenarios_doc -- --test-threads=1` pass; `cargo test --all-targets -- --test-threads=1` pass)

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
  - `IntrospectionError` is non-fatal to core transport by default; on failure, enter degraded mode and emit classed metrics/logs.
  - Only process-safety failures (panic/abort/OOM) are runtime-fatal and release-blocking.
  - Preserve source context and request identifiers; never leak secrets.
- Async model:
  - Timeout all reflection probes/decode tasks.
  - Use semaphore-limited worker pool for CPU-heavy decode.
  - Ensure cancellation token propagation through decode pipeline.
  - Require task spawn instrumentation with `task_name` and `parent_id` fields.
- Data/persistence:
  - Telemetry storage/export baseline is a phase-entry prerequisite; if missing, deliver baseline telemetry export pipeline before introspection/observability feature work proceeds.
  - Schema changes are additive and version-tagged.
- API/versioning:
  - Version metric/log schema and provide a fixed deprecation window for renamed fields: one full minor-version window and no less than 30 days.
- Observability:
  - Spans around ingest/decode/persist/replay boundaries.
  - Histograms for latency, counters for errors/retries/drops, gauges for queue depth.
  - Subscriber profile split by environment: production JSON, local pretty, debug console enabled only in `debug` profile or explicit opt-in.
- Security:
  - Strict frame/decode limits to prevent resource abuse.
  - Redaction wrappers for potentially sensitive payload fields.

## 5) Work breakdown into tickets
### Engineering
- [x] Ticket: Implement reflection cache with TTL/cap — Deliverable: bounded cache module with eviction policy — Verify: deterministic eviction/expiry tests. (done 2026-02-13, commit 2646d5703fe9b070ab86e774dad146fbdc721221, tests: `cargo test --test reflection_cache --test reflection_cache_doc -- --test-threads=1` pass)
- [x] Ticket: Build typed decode pipeline — Deliverable: `DecodedFrame` + `DecodeErrorClass` flow — Verify: integration tests for valid/malformed/oversized frames. (done 2026-02-14, commit 08cbcb6f8174a0d03697e1fa6934d51d3aec125d, tests: `cargo test --test typed_decode_pipeline --test typed_decode_pipeline_doc -- --test-threads=1` pass)
- [x] Ticket: Add timeout/cancellation guards — Deliverable: bounded introspection execution path — Verify: timeout behavior tests and cancellation propagation checks. (done 2026-02-14, commit acca4f472e8c2860ab10a948e39831c85602410a, tests: `cargo test --test introspection_execution_guards --test introspection_execution_guards_doc -- --test-threads=1` pass)
- [x] Ticket: Instrument tracing across critical boundaries — Deliverable: span coverage on transport/decode/persistence/replay — Verify: trace integration test asserts expected span fields. (done 2026-02-14, commit 047981f0ca4dce3344bea34f593037bd597a057a, tests: `cargo test --test tracing_boundary_spans --test tracing_boundary_spans_doc -- --test-threads=1` pass)
- [x] Ticket: Implement metrics schema and emitters — Deliverable: centralized metric definitions + exporters — Verify: metric snapshot tests and staging dashboard validation. (done 2026-02-14, commit 915d6c1782cbcf20a5ec4f4f384ecebb958debda, tests: `cargo test --test metrics_schema_snapshot --test introspection_metrics_schema_exporter_doc --test transport_persistence_metrics_exporter -- --test-threads=1` pass)
- [x] Ticket: Version observability schema — Deliverable: schema version field + migration notes — Verify: compatibility tests for old/new dashboards. (done 2026-02-14, commit ea4122c3e69804aff4a424a7bf49391bdcaea90b, tests: `cargo test --test metrics_schema_snapshot --test metrics_dashboard_compatibility --test introspection_metrics_schema_exporter_doc -- --test-threads=1` pass)
- [x] Ticket: Add env-aware tracing subscriber stack — Deliverable: prod JSON/local pretty/debug console profiles — Verify: integration tests assert expected format/layers. (done 2026-02-14, commit c82f6c11a8e5dc5f6ba56412eab7d699a9fd04cc, tests: `cargo test --test tracing_subscriber_profiles --test tracing_subscriber_profiles_doc --test async_debug_profile_tooling -- --test-threads=1 && cargo check --bin grip-edge` pass)
- [x] Ticket: Enforce spawn span contract — Deliverable: runtime helper that injects `task_name` + `parent_id` — Verify: trace assertions fail on missing fields. (done 2026-02-14, commit 12684f911d24848b39d6ea86cf6b8c7bf76e56fb, tests: `cargo test --test spawn_instrumentation --test spawn_instrumentation_doc -- --test-threads=1` pass)

### Testing & Quality
- [x] Ticket: Add property tests for protocol/state invariants — Deliverable: `proptest` suites with fixed CI seeds — Verify: deterministic CI pass and nightly randomized coverage. (done 2026-02-14, commit 851f9b638a296489ea14acd1c52b5e78d6a28b9f, tests: `PROPTEST_RNG_ALGORITHM=cc PROPTEST_RNG_SEED=20260214 PROPTEST_CASES=256 cargo test --test protocol_state_invariants_proptest --test protocol_state_invariants_proptest_doc -- --test-threads=1 && env -u PROPTEST_RNG_SEED PROPTEST_RNG_ALGORITHM=cc PROPTEST_CASES=2048 cargo test --test protocol_state_invariants_proptest -- --test-threads=1` pass)
- [x] Ticket: Add parser fuzz targets — Deliverable: `cargo fuzz` targets for packet parsing and archived payload access — Verify: nightly fuzz run with saved crashing inputs. (done 2026-02-14, commit 55eb0907137495dfa15e84202a2e90f7085bddd9, tests: `cargo test --test parser_fuzz_targets_manifest --test parser_fuzz_targets_doc --test phase03_parser_fuzz_runner -- --test-threads=1` pass; `TOOLCHAIN=nightly FUZZ_TIME_SECONDS=1 ARTIFACT_ROOT=ci-artifacts/phase03-fuzz scripts/phase03-nightly-parser-fuzz.sh` pass)
- [x] Ticket: Add degradation-path integration tests — Deliverable: introspection failure isolation tests — Verify: data-plane continues while degradation signal is emitted. (done 2026-02-14, commit 471daf2f579eeb05c0cf39005741d2435d614d28, tests: `cargo test --test introspection_failure_isolation --test introspection_failure_isolation_doc -- --test-threads=1` pass)
- [x] Ticket: Add load tests for budget gates — Deliverable: reproducible load scenario scripts — Verify: generated p99 latency + memory budget report. (done 2026-02-14, commit f124aa3818fb0a88d8cd9a76cddbdc7980861216, tests: `cargo test --test phase03_budget_gate_load --test phase03_budget_gate_load_doc --test phase03_budget_gate_load_runner -- --test-threads=1` pass; `PHASE03_BUDGET_SCALE=1 PHASE03_BUDGET_HARD_LIMIT_MIB=256 PHASE03_BUDGET_REPORT_PATH=ci-artifacts/phase03-budget/phase03-budget-gate-report.md scripts/phase03-budget-gate-load.sh` pass)
- [x] Ticket: Add `bolero` scenario corpus — Deliverable: stateful protocol/property suites — Verify: reproducible failures with minimized cases. (done 2026-02-14, commit 32f26458f5ace25a3f1d672fdb98cf8cfc475b74, tests: `cargo test --test phase03_bolero_scenarios_doc --test phase03_bolero_scenarios_runner --test phase03_bolero_scenarios_layout -- --test-threads=1` pass; `BOLERO_ENGINE=random BOLERO_RUNS=64 BOLERO_SEED=20260214 TOOLCHAIN=nightly ARTIFACT_ROOT=ci-artifacts/phase03-bolero scripts/phase03-bolero-scenarios.sh` pass)
- [x] Ticket: Add tracing profile tests — Deliverable: prod/local/debug profile assertions — Verify: JSON vs pretty output and console endpoint availability. (done 2026-02-16, commit fc16bd38f5660a348fb64278e58f4c4a09005214, tests: `cargo test --test tracing_subscriber_profiles -- --test-threads=1 && cargo test --test tracing_subscriber_profiles_doc -- --test-threads=1` pass)

### DevOps / Delivery
- [x] Ticket: CI pipeline integration for property/fuzz suites — Deliverable: CI smoke + nightly extended jobs — Verify: artifacts retained for failures. (done 2026-02-16, commit 3a06a384eab92f5b41a45413e6b769b222a6a2d8, tests: `cargo test --test phase03_property_fuzz_ci --test phase03_property_fuzz_doc -- --test-threads=1` pass)
- [x] Ticket: Provision dashboards and alerts — Deliverable: latency/degradation dashboards with alert thresholds — Verify: synthetic alert fire drill. (done 2026-02-16, commit e4e1046e96ae75ec193de4c745ba4296bae7451b, tests: `cargo test --test phase03_observability_dashboards_alerts --test phase03_alert_fire_drill --test phase03_alert_fire_drill_runner --test phase03_observability_dashboards_alerts_doc -- --test-threads=1` pass; `PHASE03_ALERT_FIRE_DRILL_REPORT_PATH=ci-artifacts/phase03-observability/phase03-alert-fire-drill-report.md scripts/phase03-synthetic-alert-drill.sh` pass)
- [x] Ticket: Automate release gate evaluation — Deliverable: budget-gate check in release workflow — Verify: release blocked when thresholds fail. (done 2026-02-16, commit 02ec0cf56c369afd6fe918379196fe7b64beed96, tests: `cargo test --test phase03_release_gate_workflow --test phase03_release_gate_workflow_doc --test phase03_release_gate_block_drill_runner -- --test-threads=1` pass; `bash scripts/phase03-release-gate-block-drill.sh` pass)
- [x] Ticket: Add local async-debug runbook — Deliverable: documented `tokio-console` workflow — Verify: engineer onboarding dry run. (done 2026-02-16, commit 7abc9b016f1352003f8579e87b212284814fb977, tests: `cargo test --test phase03_async_debug_runbook --test phase03_async_debug_onboarding_dry_run_runner -- --test-threads=1` pass; `bash scripts/phase03-async-debug-onboarding-dry-run.sh` pass)

### Docs / Developer Experience
- [x] Ticket: Publish telemetry schema doc — Deliverable: metric names, labels, and cardinality rules — Verify: reviewed by platform/ops. (done 2026-02-16, commit 1a0c81ed5fca0bf4c76107e8298a5ffce16f3e2f, tests: `cargo test --test phase03_telemetry_schema_doc -- --test-threads=1` pass)
- [x] Ticket: Document degraded introspection runbook — Deliverable: operational response guide — Verify: on-call dry run. (done 2026-02-16, commit 6cc02e6cbf9dd98d6c8a06f91e492bc7d556eac6, tests: `cargo test --test phase03_degraded_introspection_runbook --test phase03_degraded_introspection_oncall_dry_run_runner --test introspection_failure_isolation --test introspection_failure_isolation_doc --test phase03_alert_fire_drill -- --test-threads=1` pass; `bash scripts/phase03-degraded-introspection-oncall-dry-run.sh` pass)
- [x] Ticket: Document fuzz/property ownership — Deliverable: triage and regression policy — Verify: referenced in CONTRIBUTING. (done 2026-02-16, commit 1f1a2ccaad05743d25421885dd61d6c7e6128281, tests: `cargo test --test phase03_fuzz_property_ownership_doc --test phase03_property_fuzz_doc --test phase03_property_fuzz_ci -- --test-threads=1` pass)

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

## 9) Rollout, migration, and rollback
- Rollout steps: feature-flag introspection path, enable in canary, then broader rollout once budgets hold.
- Migration/backfill: migrate dashboards to versioned schema with compatibility period.
- Rollback strategy: disable introspection-heavy features and keep core transport/persistence telemetry baseline.

## 10) Decisions (CTO, 2026-02-13)
- Release-blocking p99 thresholds are fixed:
  - stream open <= 150ms
  - frame decode <= 8ms
  - persistence commit <= 30ms
  - replay first-byte <= 200ms
- Release-blocking memory thresholds are fixed:
  - steady-state RSS <= 70% of hard limit under reference load
  - RSS may not exceed 85% of hard limit for more than 60s
  - any OOM or unbounded-growth pattern blocks release
- Mandatory fuzz split is fixed:
  - CI: parser smoke fuzz, archived metadata validator fuzz, state-transition/property smoke suites
  - nightly: extended corpus, long-run mutational fuzz, replay/decode adversarial scenarios
- GA dashboard/alert minimum is fixed:
  - dashboards: four latency histograms, queue saturation, error-rate by class, degraded-mode state
  - alerts: latency budget breach, sustained queue saturation, memory threshold breach, degraded-mode entry
- Canary promotion/rollback thresholds are fixed:
  - promote only after minimum 24h canary with no release-blocking latency/memory breaches
  - degraded-mode entry during canary is rollback-triggering unless tied to an approved chaos experiment
- Introspection failure semantics are fixed:
  - decode/introspection failures do not crash core transport; enter degraded mode and emit classed metrics/logs
  - only panic/abort/OOM are runtime-fatal and release-blocking
- Debug console instrumentation policy is fixed: disabled in default `dev`, enabled in explicit `debug` profile or explicit opt-in.
- OSS introspection isolation defaults are fixed: CPU cap `15%`, memory cap `256 MiB`, concurrency cap `4`.

## 11) Hand-off notes to next phase
- Defer post-GA optimization and analytics enhancements.
- Preserve decode classifications and telemetry schema contracts for future iteration.
- Keep introspection failure semantics stable: degrade and signal, do not crash core data path.

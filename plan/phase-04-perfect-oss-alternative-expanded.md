# Phase 04 — Perfect OSS Alternative (Target-State) (Expanded)

> Source: phase-04-perfect-oss-alternative.md
> Last expanded: 2026-02-13
> Intent: This document expands the original phase with execution details. It does not change scope.

## 0) Source Snapshot
- Canonical source is the corresponding non-expanded phase file listed in the header.
- This expanded plan is the execution source of truth and includes CTO decisions dated 2026-02-13.

## 1) Scope expansion and delivery framing
- This phase is a long-horizon product and platform scale-up rather than a single release train.
- Work executes in capability increments (governance, multi-region, migration, ops hardening, extensibility), each independently releasable.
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
- [x] Implement workspace/project hierarchy model with immutable ownership relationships. (done 2026-02-16, commit 4004f27d7fff7330ec05ff7c52008cbdd4f8430c, tests: `cargo test --test phase04_workspace_project_hierarchy --test phase04_workspace_project_hierarchy_doc -- --test-threads=1` pass; `cargo test domain::id::tests -- --test-threads=1` pass)
- [x] Add RBAC role templates and custom policy bindings with audit logging. (done 2026-02-16, commit eb0fe0c8be44e15b98a2507923c9c2326719437b, tests: `cargo test --test phase04_rbac_policy_bindings --test phase04_rbac_policy_bindings_doc -- --test-threads=1` pass)
- [x] Implement scoped token issuance, expiry policies, and automatic rotation workflows. (done 2026-02-16, commit 67e86c30b65150ec8a24bca3fd233ae655c7501d, tests: `cargo test --test phase04_scoped_token_governance --test phase04_scoped_token_governance_doc -- --test-threads=1` pass; `cargo test domain::id::tests -- --test-threads=1` pass)
- [x] Add compliance export surfaces (audit stream, signed audit snapshots, retention controls). (done 2026-02-16, commit c83cc2bb18004a58fbb50b37361832fc941b9006, tests: `cargo test --test phase04_compliance_export_surfaces --test phase04_compliance_export_surfaces_doc -- --test-threads=1` pass)
- [x] Add control-plane idempotency model (`RequestId`, idempotency key, `24h` dedup window, conflict-on-payload-mismatch semantics). (done 2026-02-16, commit 23c575aa5e4913f1f861cd3a13acd44e6eac9881, tests: `cargo test --test phase04_control_plane_idempotency --test phase04_control_plane_idempotency_doc -- --test-threads=1` pass; `cargo test domain::id::tests -- --test-threads=1` pass)

### Track B — Multi-region reliability
- [x] Build region registry and health dissemination channel with p99 propagation `<= 5s` and stale-health cutoff at `15s`. (done 2026-02-16, commit 8505f5be5fe056aee6cd90e80327f4f092b6407e, tests: `cargo test --test phase04_region_registry_health_dissemination --test phase04_region_registry_health_dissemination_doc -- --test-threads=1` pass)
- [x] Implement weighted routing strategy supporting failover tiers and brownout behavior. (done 2026-02-16, commit 1d1563c8a737a2bbe929ddfbf712133128055e28, tests: `cargo test --test phase04_weighted_routing_strategy --test phase04_weighted_routing_strategy_doc -- --test-threads=1` pass)
- [x] Add DR runbook automation for region evacuation, traffic cutover, and rejoin. (done 2026-02-16, commit e2194f5c04e9053724c7033f502840c92b8ac282, tests: `cargo test --test phase04_dr_runbook_automation --test phase04_dr_runbook_automation_runner --test phase04_dr_runbook_automation_doc --test phase04_region_registry_health_dissemination --test phase04_weighted_routing_strategy -- --test-threads=1` pass; `bash scripts/phase04-dr-runbook-dry-run.sh` pass)
- [x] Validate recovery-point/recovery-time objectives via scheduled game days. (done 2026-02-16, commit 47aa74fcd1fda996889a00d37adba5ddb5cc3d39, tests: `cargo test --test phase04_dr_game_day_validation --test phase04_dr_game_day_validation_runner --test phase04_dr_game_day_validation_doc -- --test-threads=1` pass; `bash scripts/phase04-dr-game-day-validation.sh` pass)
- [x] Validate consistency contract by data class (strong/eventual/non-replicated) under partition/failover tests. (done 2026-02-16, commit f45f75d765ab4d675d17e7ecaf49968fa42401fc, tests: `cargo test --test phase04_consistency_contract_validation --test phase04_consistency_contract_validation_runner --test phase04_consistency_contract_validation_doc -- --test-threads=1` pass; `bash scripts/phase04-consistency-contract-validation.sh` pass)

### Track C — Compatibility and migration
- [x] Publish compatibility profile covering core ngrok CLI/API workflows and known deltas. (done 2026-02-16, commit 0d0adfd278b4b8169d86d3da967330768beb4904, tests: `cargo test --test phase04_compatibility_profile --test phase04_compatibility_profile_doc -- --test-threads=1` pass)
- [x] Build migration assistant for config translation and dry-run validation. (done 2026-02-16, commit 414ce7c323a4bd67b77fb3808caa74c766b9abdf, tests: `cargo test --test phase04_migration_assistant --test phase04_migration_assistant_doc -- --test-threads=1` pass)
- [x] Add import/export format with schema versioning and forward-compatibility notes. (done 2026-02-16, commit 600f36141d6ae9a9b47ad723fa72bc836195e858, tests: `cargo test --test phase04_import_export_format --test phase04_import_export_format_doc -- --test-threads=1` pass)
- [x] Produce migration cookbook examples for single-tenant and multi-tenant operators. (done 2026-02-16, commit ad8a7f4285ffbeac407d97110baaf43bfab52c11, tests: `cargo test --test phase04_migration_cookbook_examples --test phase04_migration_cookbook_examples_doc -- --test-threads=1` pass)

### Track D — Operational maturity
- [x] Add SLO gate automation to release pipelines (latency, error-rate, saturation, cost). (done 2026-02-16, commit dda11b2de050cac4fbde4c3ebca8b4c0328b69f7, tests: `cargo test --test phase04_slo_gate_automation --test phase04_slo_gate_automation_doc --test phase04_slo_gate_runner --test phase04_slo_gate_workflow --test phase04_slo_gate_workflow_doc --test phase04_slo_gate_block_drill_runner -- --test-threads=1` pass; `bash scripts/phase04-slo-gate-block-drill.sh` pass)
- [x] Implement chaos suite for dependency outages, region partition, and control-plane overload. (done 2026-02-16, commit 829fcffb15be7d02332eef32b0e797e5a60ef553, tests: `cargo test --test phase04_chaos_suite --test phase04_chaos_suite_runner --test phase04_chaos_suite_doc -- --test-threads=1` pass; `bash scripts/phase04-chaos-suite-check.sh` pass)
- [x] Add budget alarms with fixed governance: warn-only calibration for first 14 days per new gate, then hard-block; exception workflow follows dual-approval, 7-day TTL, max-2-active-exceptions policy. (done 2026-02-16, commit 36fb3b67c96207e32ab3d849f4944e1c5b3710a0, tests: `cargo test --test phase04_budget_alarm_governance --test phase04_budget_alarm_runner --test phase04_budget_alarm_doc -- --test-threads=1` pass; `bash scripts/phase04-budget-alarm-check.sh` pass)
- [x] Standardize incident telemetry bundles for postmortem reproducibility. (done 2026-02-16, commit 83fbd254e852774df25a5672f3557b958b3e0965, tests: `cargo test --test phase04_incident_telemetry_bundle --test phase04_incident_telemetry_bundle_runner --test phase04_incident_telemetry_bundle_doc -- --test-threads=1` pass; `bash scripts/phase04-incident-telemetry-bundle-check.sh` pass)
- [x] Keep environment-aware observability profile split (production JSON, local pretty + runtime console tooling). (done 2026-02-16, commit cd939e77120470243862f025874c763f5cf8e603, tests: `cargo test --test phase04_observability_profile_split --test phase04_observability_profile_split_runner --test phase04_observability_profile_split_doc -- --test-threads=1` pass; `bash scripts/phase04-observability-profile-split-check.sh` pass; `cargo test --test tracing_subscriber_profiles -- --test-threads=1` pass)
- [x] Maintain interactive operator status UX (`ratatui`) for live system confidence during rollout/failover. (done 2026-02-16, commit faccb8bfd5132cd08538aa38a7b22f4cc0fca1b0, tests: `cargo test --test phase04_live_operator_status_ux --test phase04_live_operator_status_ux_runner --test phase04_live_operator_status_ux_doc -- --test-threads=1` pass; `bash scripts/phase04-live-operator-status-ux-check.sh` pass; `cargo test --test status_output -- --test-threads=1` pass)

### Track E — Extensibility
- [x] Define versioned hook lifecycle (`pre_auth`, `post_auth`, `policy_eval`, `endpoint_lifecycle`). (done 2026-02-16, commit 45db06e709f393b744877fb4d4dcb15dae1d74b4, tests: `cargo test --test phase04_hook_lifecycle --test phase04_hook_lifecycle_runner --test phase04_hook_lifecycle_doc -- --test-threads=1` pass; `bash scripts/phase04-hook-lifecycle-check.sh` pass)
- [x] Ship plugin SDK contracts with compatibility tests and semver policy. (done 2026-02-16, commit 177d19ebb0505bd88530964860bfde2705ea3848, tests: `cargo test --test phase04_plugin_sdk_contract --test phase04_plugin_sdk_contract_runner --test phase04_plugin_sdk_contract_doc -- --test-threads=1` pass; `bash scripts/phase04-plugin-sdk-contract-check.sh` pass)
- [x] Add process-boundary IPC protocol and sandbox/quota enforcement for extension execution. (done 2026-02-16, tests: `cargo test --test phase04_extension_process_boundary --test phase04_extension_process_boundary_runner --test phase04_extension_process_boundary_doc -- --test-threads=1` pass; `bash scripts/phase04-extension-process-boundary-check.sh` pass)
- [x] Provide extension certification checklist (security, latency, resource profile). (done 2026-02-16, tests: `cargo test --test phase04_extension_certification_checklist --test phase04_extension_certification_checklist_runner --test phase04_extension_certification_checklist_doc -- --test-threads=1` pass; `bash scripts/phase04-extension-certification-check.sh` pass)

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
  - **Mitigation:** Introduce staged gate strictness with a fixed 14-day calibration window per new gate before hard-block enforcement, with baseline tracking.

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
- Keep compatibility shims available for one full minor-version window after each breaking delta announcement.
- Use feature flags for policy/plugin paths with fast-disable controls (disable propagation <=60 seconds, no process restart required).
- Publish operator runbooks and upgrade guides before each milestone reaches default-on.

## 9) Decisions (CTO, 2026-02-13)
- Compatibility parity declaration requires Tier-1.
  - Tier-1 scope: core CLI lifecycle/auth workflows, control API lifecycle parity, domain binding parity, migration docs for known deltas.
  - Tier-1 parity gate: 100% pass on P0 compatibility scenarios and >=98% pass across full Tier-1 matrix.
- DR targets are fixed by deployment reference:
  - OSS reference: `RTO <= 30m`, `RPO <= 15m`.
  - Enterprise reference: `RTO <= 10m`, `RPO <= 5m`.
- Minimum viable extension security model is fixed:
  - out-of-process execution only
  - signed packages/manifests and explicit capability grants
  - deny-by-default network egress
  - CPU/memory/time quotas with kill-on-timeout
  - audit log for each policy/plugin invocation and decision
- Non-negotiable operator UX baseline is fixed:
  - structured diagnostics with stable code/remediation text
  - live status view showing saturation/degraded state
  - one-command diagnostics bundle export
  - clear degraded/failover reason visibility in CLI and logs
- Workspace-tier rollout progression policy is fixed:
  - `internal -> design partners` requires minimum 7 days with no Sev-1 incidents attributable to new capability and all release-blocking SLO gates green
  - `design partners -> broad OSS` requires minimum 14 days, at least 3 distinct partner tenants, no Sev-1 incidents, and no open release-blocking defects
- Operational gate exception policy is fixed:
  - hard-block gates may be bypassed only via time-bound exception with dual approval (engineering owner + on-call SRE)
  - exception TTL is maximum 7 days and requires explicit rollback plan + owner
  - maximum 2 concurrent active exceptions per gate class
- Operational gate calibration policy is fixed:
  - each newly introduced hard-block gate runs in warn-only mode for 14 days before enforcement
  - promotion to hard-block requires baseline tracking coverage for that gate class
- Control-plane idempotency dedup policy is fixed:
  - dedup retention window is `24h` for mutating API idempotency keys
  - same key + same normalized request payload returns prior result
  - same key + different normalized payload is rejected with conflict (`409`)
- Region-health dissemination staleness policy is fixed:
  - health-state propagation p99 between routing nodes must be `<= 5s`
  - endpoint/region health older than `15s` is treated as stale and removed from primary routing set until refreshed
- OSS default plugin/policy execution quotas are fixed:
  - CPU cap `20%` per worker process
  - memory cap `128 MiB` per worker process
  - timeout budgets: `policy_eval <= 250ms`, other hook calls `<= 1s`, kill-on-timeout required

## 10) Hand-off notes
- Preserve no-panic and bounded-resource invariants from foundational phases as non-negotiable constraints.
- Treat compatibility docs and migration tooling as first-class deliverables, not post-release add-ons.
- Keep policy/extensibility APIs versioned and stability-scoped to avoid ecosystem churn.
- Do not regress mandatory task span metadata (`task_name`, `parent_id`) or hot-path serialization/allocation constraints (`rkyv` validation + pooled buffers).

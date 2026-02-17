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
- [x] Production topology supports horizontal scale and region failover with tested runbooks. (done 2026-02-17; verify: `bash scripts/phase04-governance-reliability-check.sh` pass; `cargo test --test phase04_region_registry_health_dissemination --test phase04_weighted_routing_strategy --test phase04_dr_runbook_automation --test phase04_dr_runbook_automation_doc --test phase04_dr_runbook_automation_runner --test phase04_dr_game_day_validation --test phase04_dr_game_day_validation_doc --test phase04_dr_game_day_validation_runner -- --test-threads=1` pass)
- [x] Full token/session governance includes scope-based credentials, audit logs, and rotation policy automation. (done 2026-02-17; verify: `bash scripts/phase04-governance-reliability-check.sh` pass; `cargo test --test phase04_scoped_token_governance --test phase04_scoped_token_governance_doc --test phase04_compliance_export_surfaces --test phase04_compliance_export_surfaces_doc -- --test-threads=1` pass)
- [x] Observability stack provides cost-safe high-cardinality controls and standardized telemetry contracts. (done 2026-02-17; verify: `bash scripts/phase04-observability-instrumentation-check.sh` pass; `cargo test --test phase03_metric_label_policy --test phase03_telemetry_schema_doc --test metrics_schema_snapshot --test metrics_dashboard_compatibility -- --test-threads=1` pass)
- [x] Platform compatibility report published for migration scenarios and known gaps. (done 2026-02-17; verify: `bash scripts/phase04-platform-compatibility-report-check.sh` pass; `bash scripts/phase04-compatibility-adversarial-check.sh` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Performance/security gates pass under prolonged adversarial and failure-injection test suites. (done 2026-02-17; verify: `bash scripts/phase04-prolonged-adversarial-gates-check.sh` pass; `bash scripts/phase04-compatibility-adversarial-check.sh` pass; `cargo test --all-targets -- --test-threads=1` pass)
- [x] Async task instrumentation contract (`task_name`, `parent_id`) is continuously enforced and audited platform-wide. (done 2026-02-17; verify: `bash scripts/phase04-observability-instrumentation-check.sh` pass; `cargo test --test spawn_instrumentation --test spawn_instrumentation_doc -- --test-threads=1` pass)
- [x] Operator-facing errors expose structured codes and remediation text (no raw runtime internals by default). (done 2026-02-17; verify: `bash scripts/phase04-control-plane-api-contract-check.sh` pass; `cargo test --test error_taxonomy --test error_taxonomy_doc --test control_api -- --test-threads=1` pass)
- [x] Consistency contract is implemented and tested across region failover scenarios. (done 2026-02-17; verify: `bash scripts/phase04-governance-reliability-check.sh` pass; `cargo test --test phase04_consistency_contract_validation --test phase04_consistency_contract_validation_doc --test phase04_consistency_contract_validation_runner -- --test-threads=1` pass)
- [x] Plugin/policy execution is process-isolated with enforceable CPU/memory/time quotas.
- [x] All mutating control-plane APIs require idempotency keys and dedup storage/expiry policy. (done 2026-02-17; verify: `bash scripts/phase04-control-plane-api-contract-check.sh` pass; `cargo test --test control_api --test control_api_contract --test phase04_control_plane_idempotency --test phase04_control_plane_idempotency_doc -- --test-threads=1` pass)

## Scope
### In scope
- Enterprise-grade control plane and governance.
- Multi-region edge architecture and resilience.
- Advanced developer productivityw  and migration path tooling.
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
- Observability and introspection remain bounded and non-blocking relative to data-plane success.
- Security-sensitive features require threat model updates and redaction-by-default logging.
- Keep data-plane metadata on zero-copy validated serialization (`rkyv` + validation) and preserve buffer-pooling strategy in all new high-throughput paths.
- Consistency classes are contractually documented:
  - strong consistency: auth + config mutations
  - eventual consistency: telemetry/analytics
  - non-replicated or ephemeral: transient session runtime state
- Plugins/policies never run in-process with core transport/runtime.

## Decisions (CTO, 2026-02-13)
- Compatibility parity declaration requires Tier-1.
  - Tier-1 scope: core CLI lifecycle/auth workflows, control API lifecycle parity, domain binding parity, and migration docs for known deltas.
  - Tier-1 parity gate: 100% pass on P0 compatibility scenarios and >=98% pass across full Tier-1 matrix.
- Compatibility shim retention window is fixed: one full minor-version window after each breaking delta announcement.
- DR targets are fixed by deployment reference:
  - OSS reference: `RTO <= 30m`, `RPO <= 15m`.
  - Enterprise reference: `RTO <= 10m`, `RPO <= 5m`.
- Minimum viable extension security model is fixed:
  - out-of-process execution only
  - signed package/manifests and explicit capability grants
  - deny-by-default network egress
  - CPU/memory/time quotas with kill-on-timeout
  - audit log for each policy/plugin invocation and decision
- Non-negotiable operator UX baseline is fixed:
  - structured diagnostics with stable code/remediation text
  - live status view showing saturation/degraded state
  - one-command diagnostics bundle export
  - clear degraded/failover reason visibility in CLI and logs
- Feature-flag fast-disable SLA is fixed for policy/plugin paths:
  - disable propagation <=60 seconds
  - no process restart required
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

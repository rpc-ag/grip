# CTO Decisions — Plan Clarifications (2026-02-13)

Status: Approved and effective immediately.

Scope: Applies to all documents in `plan/`. These decisions resolve and override current "Open questions" sections unless a later dated decision log supersedes them.

## Phase 00 — OSS MVP

1. Custom domains are not MVP scope.
   - Decision: MVP ships wildcard/shared domain flow only.
   - Timing: custom domains move to immediate post-MVP (Phase 02 beta milestone).

2. Agent auto-upgrade is not required for MVP.
   - Decision: ship manual upgrade flow + `grip upgrade check` command.
   - Constraint: no background self-update daemon in MVP.

3. ngrok migration compatibility priorities are fixed as:
   - P0: CLI workflow compatibility (`login`, `http`, `tcp`, `status`, `logout`) and common flag aliases.
   - P1: control API lifecycle compatibility (`create/list/delete`, token lifecycle).
   - P2: webhook/dev-tooling compatibility after MVP stability gates pass.

4. `grip status` UX default:
   - Decision: default output is non-interactive, machine-readable plain mode.
   - Decision: live `ratatui` mode is opt-in via `--live`.

## Phase 01 — Correctness Kernel

1. Default actor inbox capacities (messages):

| Actor | dev | default | high-throughput |
|---|---:|---:|---:|
| `ConnSupervisor` | 128 | 512 | 2048 |
| `StreamRegistry` | 256 | 1024 | 4096 |
| `PersistenceWorker` | 256 | 1024 | 4096 |
| `IntrospectionWorker` | 64 | 256 | 1024 |

2. Control-plane overflow policy:
   - Decision: control-plane messages are non-lossy.
   - Behavior: reject-on-overflow with typed overload errors; never silent drop.

3. Shared concurrent map usage in this phase:
   - Decision: no `DashMap` in Phase 01 core flow.
   - Exception policy: allowed only behind ADR + benchmark evidence of actor-query bottleneck.

4. Typestate rollout scope:
   - Decision: enforce typestate now for auth/session-critical transitions.
   - Decision: complete lifecycle typestate expansion is incremental in later phases.

5. Saturation guardrail thresholds:
   - Warning: queue utilization `> 90%` sustained for `30s`.
   - Degraded mode trigger: queue utilization `> 95%` sustained for `60s`.

## Phase 02 — Transport + Persistence

1. Replay retention and storage budget (GA baseline):
   - Decision: retain replay data for `72h` or until `20 GiB` per node, whichever comes first.
   - Eviction policy: oldest-first, deterministic, with metric emission.

2. QUIC -> WS fallback behavior:
   - Decision: automatic fallback is enabled by default.
   - Policy: fallback after two consecutive QUIC connect failures within 60s; retry QUIC probe after 5 minutes on WS.

3. Reconnect-storm release criteria (blocking):
   - No panic, abort, or OOM.
   - At least 99% of idempotent sessions recover within 60s after network recovery.
   - Queue saturation above 90% must not persist longer than 30s continuously.
   - Retry rates remain bounded by configured token bucket (no herd retry spikes).

4. Fixed-page buffer pool defaults:

| Profile | Page size | Page count | Approx pool size |
|---|---:|---:|---:|
| `dev` | 4 KiB | 1024 | 4 MiB |
| `default` | 4 KiB | 8192 | 32 MiB |
| `high-throughput` | 8 KiB | 32768 | 256 MiB |

5. Default OSS `CommitPolicy`:
   - Profile name: `balanced-durable` (default).
   - `max_batch_items = 128`
   - `max_batch_delay = 8ms`
   - `fsync_mode = EveryBatch`

## Phase 03 — Introspection + Observability

1. Release-blocking p99 latency budgets:
   - Stream open p99 <= 150ms
   - Frame decode p99 <= 8ms
   - Persistence commit p99 <= 30ms
   - Replay first-byte p99 <= 200ms

2. Release-blocking memory budgets:
   - Steady-state RSS <= 70% of configured hard limit under reference load.
   - RSS may not exceed 85% of hard limit for longer than 60s.
   - Any OOM or unbounded-growth pattern is release-blocking.

3. Fuzz target split (mandatory):
   - CI: parser smoke fuzz + archived metadata validator fuzz + state-transition/property smoke suites.
   - Nightly: extended corpus fuzz, long-run mutational fuzz, replay/decode adversarial scenarios.

4. Dashboard/alert minimum for GA:
   - Required dashboards: the four latency histograms above, queue saturation, error rate by class, degraded mode state.
   - Required alerts: latency budget breach, sustained queue saturation, memory threshold breach, degraded-mode entry.

5. `tokio-console` enablement policy:
   - Decision: disabled in normal `dev` profile by default.
   - Decision: enabled in explicit `debug` profile or explicit opt-in flag/env.

6. OSS introspection isolation defaults:
   - CPU share cap: 15% process CPU budget.
   - Memory cap: 256 MiB.
   - Concurrency cap: 4 concurrent introspection tasks.

## Phase 04 — Perfect OSS Alternative

1. Mandatory compatibility tier for parity claim:
   - Decision: Tier-1 is required for parity declaration.
   - Tier-1 includes: core CLI lifecycle/auth workflows, control API lifecycle parity, domain binding parity, migration documentation for known deltas.

2. DR targets by deployment reference:
   - OSS reference: `RTO <= 30m`, `RPO <= 15m`.
   - Enterprise reference: `RTO <= 10m`, `RPO <= 5m`.

3. Minimum viable extension security model:
   - Out-of-process execution only.
   - Signed package/manifests and explicit capability grants.
   - Deny-by-default network egress.
   - Enforced CPU/memory/time quotas with kill-on-timeout.
   - Audit log for every policy/plugin invocation and decision.

4. Non-negotiable operator UX baseline:
   - Structured diagnostics with stable code + remediation text.
   - Live status surface (`grip status --live`) showing saturation/degraded state.
   - One-command diagnostics bundle export for incident triage.
   - Clear degraded-mode and failover reason visibility in CLI and logs.

## Execution note

These defaults are now execution contracts. Delivery teams should implement against them immediately and only reopen via ADR + measured evidence.

## Audit outcome (2026-02-13, latest pass)

- No unresolved clarification/decision blockers remain in canonical phase plans.
- Expanded phase plans were normalized to source snapshots plus execution details to remove stale duplicate question blocks.

## Wording lock (2026-02-13)

- Observability console policy is explicit across plan docs:
  - default `dev` uses pretty logs only
  - runtime console (`console-subscriber`/`tokio-console`) is enabled only in `debug` profile or explicit opt-in
- Observability/introspection guardrail language is explicit: bounded and non-blocking relative to data-plane success.
- Phase 04 execution framing is directive (not advisory): capability increments are independently releasable execution units.

## Execution freeze decision (2026-02-13, final pass)

- Clarification phase is closed for the current planning set.
- Teams execute against current phase documents and this decision log as binding scope/behavior.
- New clarifications are accepted only via ADR with measurable evidence of blocker, risk reduction, or material delivery impact.

## Addendum A — Residual ambiguity closure (2026-02-13)

- Async serialization control policy is explicit in Phase 02: bounded semaphore control is mandatory for profiled CPU-heavy serialization/deserialization hot paths.
- `bytes` dependency policy is explicit in Phase 01: feature-gated and disabled by default; enable only with profiling evidence.
- Migration rollout policy wording is explicit: runtime feature flags are used during migration (not conditional language).
- Metric contract continuity wording is explicit: next phase must extend metric names, not rename them.
- Operator error diagnostics policy is explicit in `init.md`: top-level/reporting errors must implement `miette::Diagnostic`.

## Addendum B — Template wording closure (2026-02-13)

- Rollout/migration sections are mandatory execution content for all phases; template phrase "`if applicable`" is removed from active phase plans.
- Phase 01 CI quality gate wording is explicit: warnings are denied for phase-owned crates (exceptions require ADR).

## Addendum C — Remaining soft-phrase closure (2026-02-13)

- Phase 00 dependency policy is explicit: Phase 00 is independently shippable and integrates later-phase primitives only through stable adapters after compatibility tests pass.
- Phase 01 contract governance is explicit: internal messages are versioned on every breaking contract change.
- `init.md` verification policy is explicit: `kani` nightly coverage is mandatory for the critical invariant set (connection transitions, auth/session typestate, backpressure contracts).
- `init.md` secret handling policy is explicit:
  - token material zeroization is required; non-zeroizable paths must be recorded as tracked security exceptions
  - constant-time comparison is required for all secret material comparisons

## Addendum D — Telemetry and error-boundary closure (2026-02-13)

- `parent_id` span field policy is explicit across runtime tasks:
  - `parent_id` is always emitted
  - when no parent span exists, emit `parent_id="root"`
- Error boundary policy is explicit:
  - `anyhow` is allowed only at binary edges
  - `anyhow` is forbidden in internal subsystem boundaries

## Addendum E — Prerequisite and pool-activation closure (2026-02-13)

- Phase 01 workspace structure policy is explicit:
  - domain crate/module isolation is mandatory in Phase 01; if absent, it is created during Phase 01 execution
  - isolation pools are split by phase: I/O + blocking implemented in Phase 01; introspection and plugin/policy pools are interface-defined with quotas and activated in later phases
- Phase 02 prerequisite policy is explicit:
  - storage schema baseline must exist at phase entry
  - if missing, baseline schema migration is delivered first, then transport/persistence feature work proceeds
- Phase 03 prerequisite policy is explicit:
  - telemetry storage/export baseline must exist at phase entry
  - if missing, baseline telemetry export pipeline is delivered first, then introspection/observability feature work proceeds

## Addendum F — Dependency selection closure (2026-02-13)

- Token-bucket implementation standard is `governor` for Phase 01+ runtime fairness controls.
  - Any replacement requires ADR approval plus benchmark evidence of measurable gain without correctness regression.
- Fixed-page buffer pooling standard is `sharded-slab` for Phase 02 transport hot paths.
  - Any replacement requires ADR approval plus benchmark evidence of measurable gain without allocation/regression risk.

## Addendum G — Profile and compatibility-window closure (2026-02-13)

- Phase 00 profile behavior is explicit:
  - default profile is `production`
  - `debug`, `chaos`, and `introspection` are opt-in only
  - profile resolution precedence is fixed: CLI `--profile` > `GRIP_PROFILE` env > config file > `production`
- Phase 00 cross-phase integration gate is explicit:
  - consume Phase 01/02 primitives only through stable adapters after compatibility tests pass
- Phase 04 compatibility shim policy is explicit:
  - retain shims for one full minor-version window after each breaking delta announcement

## Addendum H — Window and benchmark-threshold closure (2026-02-13)

- Telemetry schema rename deprecation window is fixed:
  - one full minor-version window and no less than 30 days
- Operational gate rollout calibration window is fixed:
  - 14 days per newly introduced gate before hard-block enforcement
- Hot-path JSON decode policy is fixed:
  - `serde_json` remains default
  - `simd-json` may be enabled only behind feature flag and only after benchmark evidence of >=10% p95 decode-latency improvement with no correctness regressions

## Addendum I — Rollout-control threshold closure (2026-02-13)

- Phase 02 canary control is explicit:
  - promotion requires minimum 24h canary with no release-blocking failures
  - rollback is immediate on panic/abort/OOM, or on repeated budget breaches across two consecutive 5-minute windows
- Phase 03 canary control is explicit:
  - promotion requires minimum 24h canary with no release-blocking latency/memory breaches
  - degraded-mode entry during canary is rollback-triggering unless tied to an approved chaos experiment
- Phase 04 feature-flag operations control is explicit:
  - policy/plugin fast-disable propagation must complete within 60 seconds
  - fast-disable must not require process restart

## Addendum J — Failure-semantics and rollback-schema closure (2026-02-13)

- Phase 03 introspection failure semantics are explicit:
  - decode/introspection failures are non-fatal to core transport and must enter degraded mode with classed telemetry
  - only process-safety failures (panic/abort/OOM) are runtime-fatal and release-blocking
- Phase 02 persistence rollback schema policy is explicit:
  - rollback is config/feature-flag based only; schema downgrade is not permitted during rollback windows
  - forward-compatible reads are mandatory before production enablement

## Addendum K — Phase 04 idempotency/staleness/quota closure (2026-02-13)

- Control-plane idempotency dedup policy is explicit:
  - dedup retention window is `24h` for mutating API idempotency keys
  - same key + same normalized request payload returns prior result
  - same key + different normalized payload is rejected with conflict (`409`)
- Region-health dissemination staleness policy is explicit:
  - health-state propagation p99 between routing nodes must be `<= 5s`
  - endpoint/region health older than `15s` is treated as stale and removed from primary routing set until refreshed
- OSS default plugin/policy execution quotas are explicit:
  - CPU cap `20%` per worker process
  - memory cap `128 MiB` per worker process
  - timeout budgets: `policy_eval <= 250ms`, other hook calls `<= 1s`, kill-on-timeout required

## Addendum L — Phase 02 buffer thresholds and Phase 04 gate governance closure (2026-02-13)

- Phase 02 buffer-pool acceptance thresholds are explicit (reference churn workload):
  - pool hit ratio must be `>= 95%`
  - fresh allocations per frame p99 must be no worse than `+10%` versus pre-pool baseline
  - 30-minute soak RSS drift must remain within `<= 5%`
- Phase 04 compatibility parity gating is explicit:
  - Tier-1 parity claim requires 100% pass on P0 scenarios and `>=98%` pass across full Tier-1 compatibility matrix
- Phase 04 workspace-tier rollout progression is explicit:
  - `internal -> design partners`: minimum 7 days, no capability-attributed Sev-1 incidents, release-blocking SLO gates green
  - `design partners -> broad OSS`: minimum 14 days, at least 3 distinct partner tenants, no capability-attributed Sev-1 incidents, no open release-blocking defects
- Phase 04 operational gate exception policy is explicit:
  - hard-block gate bypass requires dual approval (engineering owner + on-call SRE)
  - exception TTL is maximum 7 days with explicit rollback plan and owner
  - maximum 2 concurrent active exceptions per gate class

## Addendum M — Threshold wording and gate-calibration alignment closure (2026-02-13)

- Phase 01 saturation observability wording is explicit in phase docs:
  - warning threshold is `>90%` queue utilization sustained for `30s`
  - degraded threshold is `>95%` queue utilization sustained for `60s`
- Phase 02 persistence queue backpressure activation is explicit:
  - soft backpressure activates at `>80%` write-queue utilization sustained for `10s`
  - overload reject-on-overflow activates at `>95%` immediate or `>90%` sustained for `30s`
- Phase 02 buffer-pool checklist verification is explicit:
  - fresh allocations/frame p99 no worse than `+10%` versus pre-pool baseline
  - pool hit ratio `>=95%` and 30-minute RSS drift `<=5%`
- Phase 04 operational gate calibration policy is explicit in phase docs:
  - every new hard-block gate runs warn-only for 14 days before enforcement
  - hard-block promotion requires baseline tracking coverage for that gate class

## Addendum N — MVP reconnect contract and baseline-alignment closure (2026-02-13)

- Phase 00 MVP reconnect contract is explicit:
  - exponential backoff with jitter (base `250ms`, max interval `30s`)
  - after `12` consecutive reconnect failures, agent enters terminal `NeedsAttention` until manual user action
  - `grip status` must report retry attempt, next retry delay, and last failure reason
- `init.md` saturation and isolation baselines are aligned to approved phase decisions:
  - mailbox warning at `>90%` for `30s`, degraded trigger at `>95%` for `60s`
  - introspection isolation defaults: CPU cap `15%`, memory cap `256 MiB`, concurrency cap `4`
- Phase 01 expanded soak-check verification is explicit:
  - 30-minute soak with queue depth p95 `<=80%` capacity and RSS drift `<=5%`

## Addendum O — Task implementation playbook closure (2026-02-13)

- A prescriptive implementation playbook for open phase tasks is published:
  - `plan/task-implementation-notes-2026-02-13.md`
- Implementation defaults in that playbook are binding when task wording is non-specific.
- Deviation policy is explicit:
  - if a team cannot follow the playbook due to technical constraints, open ADR before altering task acceptance criteria.

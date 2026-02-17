# Task Implementation Notes (CTO, 2026-02-13)

Status: Approved default implementation approach for open tasks in `plan/phase-*.md`.

Scope:
- Applies to Phase 00 through Phase 04 task lists.
- If a task has multiple valid implementations and no prior binding decision, these notes are the default.
- Deviation requires ADR or explicit CTO approval.

## Cross-cutting defaults
- Ship tasks in thin vertical slices: API/logic/tests/docs in one PR; avoid large "framework first" branches.
- Keep runtime behavior profile-driven: `production` default, `debug|chaos|introspection` opt-in only.
- Enforce spawn instrumentation through one shared helper/macros; direct `tokio::spawn` in phase-owned modules is disallowed.
- Treat schemas/contracts as code: version fields are mandatory for control API, telemetry payloads, and persisted metadata.
- Gate merges on phase test sets first, then nightly reliability/fuzz jobs; do not block daily delivery on long random campaigns.

## Phase 00 - OSS MVP
### Product + engineering tasks
- `Define MVP command UX and help text conventions`:
  - Use `clap` derive command tree with one `Cli` root and subcommand modules per command.
  - Standardize exit codes: `0` success, `2` usage/config error, `10+` runtime/operator errors.
- `Implement control API v1 for tunnel lifecycle and token validation`:
  - Implement `create/list/delete` tunnel endpoints with strict ownership checks.
  - Return stable machine-readable error codes from `miette`-compatible error mapping.
- `Implement ingress route resolution (host/path/tcp) and offline tunnel behavior`:
  - Resolve in deterministic order: exact host+path > host wildcard > default.
  - Offline tunnel requests return stable unavailable response with remediation text.
- `Add endpoint policy module (naming rules, collision behavior, ownership)`:
  - Enforce lowercase canonical names and deterministic conflict response (`409`).
  - Ownership mismatch is hard deny and audited.
- `Implement ratatui live status dashboard`:
  - Minimum widgets are fixed: requests/sec sparkline, last 5 requests, tunnel p99 latency.
  - Non-interactive status remains default output.
- `Add feature profile wiring`:
  - Resolve profile precedence exactly as decided: CLI > env > config > production.
  - Reject unknown profile names at startup.

### Testing + docs tasks
- `Reconnect storm smoke test with bounded retry assertions`:
  - Assert backoff base `250ms`, cap `30s`, terminal `NeedsAttention` after 12 consecutive failures.
- `CLI snapshot tests for miette output`:
  - Assert `code`, `help`, and concise root cause text are present.
- `Quickstart validation`:
  - Run in clean environment with documented commands only; no hidden local assumptions.

## Phase 01 - Correctness Kernel
### Engineering task order (fixed)
1. Define newtypes and typestate transitions.
2. Introduce `GripError` hierarchy and operator-facing diagnostics.
3. Introduce shared `Actor` trait and mailbox modes.
4. Add shutdown coordinator and supervision behavior.
5. Add resource budget derivation and fairness hooks.

### Implementation notes
- `Define ID newtypes and validation constructors`:
  - Keep constructors infallible only for guaranteed-safe inputs; otherwise use `TryFrom`.
  - Keep serialization format stable and explicit.
- `Implement typestate session transitions`:
  - Restrict mutable transition APIs to legal states only; illegal calls should fail at compile time where possible.
- `Build shared runtime Actor trait`:
  - `run()` owns receive loop; workers only implement message handling and shutdown hooks.
- `Implement actor mailbox mode transitions`:
  - Reject new work in `Draining` and above with typed overload/shutdown errors.
- `Implement budget invariant metrics/assertions`:
  - Enforce at startup and runtime; treat startup-invalid configs as fatal config errors.

### Testing tasks
- `Add typestate API tests`:
  - Use compile-fail tests for illegal transitions and runtime tests for boundary/error paths.
- `Add short soak test profile`:
  - Use fixed 30-minute profile; pass criteria are queue depth p95 `<=80%` and RSS drift `<=5%`.

## Phase 02 - Transport + Persistence
### Engineering defaults
- `TransportAdapter` tasks:
  - Implement one adapter contract and run one shared conformance suite against QUIC and WS.
  - Canonical trace equivalence is mandatory for merge.
- `Reconnect policy machine`:
  - Reuse bounded exponential jitter policy and explicit terminal states; emit reason-class metrics.
- `Persistence actor integration`:
  - Single-owner writer actor only; no cross-task write transactions.
  - Apply `CommitPolicy` defaults already decided (`128`, `8ms`, `EveryBatch`).
- `Replay streaming`:
  - Sliding-window only; enforce per-request max replay limits and downstream window adherence.
- `Transport buffer pool`:
  - Use `sharded-slab` fixed-page leases in hot loops.
  - Acceptance: allocations/frame p99 no worse than `+10%` and soak RSS drift `<=5%`.
- `rkyv metadata schema`:
  - Embed schema version in data-plane headers and reject unsupported versions deterministically.

### Rollout + ops tasks
- Canary progression is fixed by earlier decisions: minimum 24h canary, immediate rollback on panic/abort/OOM or repeated budget breaches.
- Rollback never performs schema downgrade; only feature/config rollback is allowed.

## Phase 03 - Introspection + Observability
### Engineering defaults
- `Reflection cache with TTL/cap`:
  - Use bounded cache with explicit eviction policy and deterministic expiry behavior.
- `Typed decode pipeline`:
  - Decode failures are classed and non-fatal to core transport by default.
- `Tracing + metrics schema`:
  - Centralize schema constants in one module; no ad hoc metric/log field names.
- `Subscriber profile wiring`:
  - Production JSON logs; local pretty logs; debug console only in debug/opt-in mode.
- `Introspection budget guards`:
  - Enforce fixed defaults: CPU `15%`, memory `256 MiB`, concurrency `4`.
- `Runtime self-protection controller`:
  - Trigger degraded behavior before collapse; prioritize core transport continuity.

### Test/CI defaults
- CI runs smoke property/fuzz suites with fixed seeds.
- Nightly runs extended mutational suites and seeded chaos scenarios.
- Release-gate report must include all fixed p99 and memory thresholds from phase decisions.

## Phase 04 - Perfect OSS Alternative
### Track A (governance) defaults
- Use immutable workspace/project ownership links and explicit RBAC bindings.
- Idempotency store semantics are fixed:
  - retain 24h
  - same key + same normalized payload replays prior result
  - same key + different payload returns `409`

### Track B (multi-region) defaults
- Routing decisions use health-filtered weighted policy.
- Health dissemination gates are fixed:
  - p99 propagation `<=5s`
  - state older than `15s` is stale and excluded from primary routing.

### Track C (compatibility/migration) defaults
- Publish Tier-1 profile first; parity claim only after Tier-1 gate pass criteria are met.
- Provide dry-run migration mode that reports deltas without mutating target config.

### Track D (operational maturity) defaults
- Gate lifecycle is fixed:
  - warn-only for first 14 days per new gate
  - hard-block only after baseline coverage is present
- Exception workflow is fixed:
  - dual approval
  - max 7-day TTL
  - max 2 concurrent exceptions per gate class

### Track E (extensibility) defaults
- Plugins/policies run out-of-process only.
- Enforce quotas/timeouts already fixed:
  - CPU `20%`, memory `128 MiB`, `policy_eval <=250ms`, other hooks `<=1s`, kill-on-timeout.

## Execution notes for leads
- Treat this file as implementation playbook for planning tasks; it is intentionally prescriptive.
- When tasks are split into issues, copy the relevant bullets directly into issue acceptance criteria.
- If implementation reality conflicts with these notes, open ADR before changing task definitions.

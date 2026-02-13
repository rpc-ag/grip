# Phase 00 — OSS MVP (Better-than-Baseline ngrok Alternative)

## Executive intent
- Ship a practical, self-hostable tunnel product that works end-to-end for developers in under 15 minutes.
- Prioritize user outcomes first: stable public endpoint, reliable reconnects, clear CLI UX, and safe-by-default auth.
- Constrain scope so the project can be used in real workflows before advanced platform hardening.

## Outcomes and success criteria
- A user can run `grip edge` + `grip http 3000` and receive a working public URL.
- Public ingress routes HTTP traffic to local services with deterministic host/path routing behavior.
- Agent reconnect behavior is bounded and user-visible (status + terminal errors).
- Auth tokens can be created, rotated, and revoked; unauthorized tunnel creation is blocked.
- Basic operator observability exists: structured logs, health endpoint, queue/backpressure counters.
- One-click local deployment path exists (Docker Compose) with documented environment variables.
- User-facing failures are actionable: error codes + help text replace raw OS/runtime error dumps.
- Repository governance baseline is in place (`docs/adr/` + `RED_LINES.md`) to prevent architectural drift.

### Definition of Done
- [x] CLI supports `login`, `http`, `tcp`, `status`, and `logout` commands. (done 2026-02-13, commit 7a5bd078f74db597ee5c3f439a978f6a515a8617, tests: `cargo test --test mvp_cli_command_support` pass)
- [x] Edge exposes minimal control API for tunnel lifecycle (`create/list/delete`) and token validation.
- [x] Endpoint strategy documented: default wildcard domain + custom domain path. (done 2026-02-13, commit 9a6b881b11d116662e9db6139285fb4bf4f6704f, tests: `cargo test --test endpoint_strategy_doc` pass)
- [x] TLS strategy documented and runnable in dev/staging (self-signed or proxy-terminated). (done 2026-02-13, commit e99e7f1ac1e5b4a3559f8903589c0938eb474436, tests: `cargo test --test tls_strategy_doc` pass)
- [x] Quickstart and troubleshooting docs validated by a clean-machine test. (done 2026-02-13, commit 9750bd776079201091c97c837965143fcdbdf2e7, tests: `cargo test --test clean_machine_docs_validation --test quickstart_doc --test troubleshooting_matrix_doc` pass)
- [x] CLI argument parsing is implemented with `clap` derive and explicit profile selection precedence (`--profile` > `GRIP_PROFILE` > config file > `production`).
- [x] User-facing runtime errors use `miette::Diagnostic` with remediation guidance.
- [x] `grip status` includes a live `ratatui` view (requests/sec, recent requests, tunnel p99 latency).
- [x] Feature profile scaffolding exists (`production`, `debug`, `chaos`, `introspection`) with explicit defaults (`production` default; others opt-in only).
- [x] `RED_LINES.md` is published and enforced in PR checklist.

## Scope
### In scope
- MVP user journey (install -> authenticate -> start tunnel -> inspect status -> revoke).
- Control-plane API and tunnel lifecycle primitives.
- Public endpoint routing behavior for HTTP and TCP.
- Self-host deployment baseline (single-node) and operator runbook.

### Out of scope
- Full semantic parity with proprietary ngrok features.
- Advanced replay, deep introspection, and production SLO automation.
- Multi-region failover and enterprise policy controls.

## Architecture and implementation notes
- Keep existing correctness constraints (bounded queues, no panic paths, explicit backpressure).
- Use a thin product surface over Phase 01/02 internals:
  - CLI surface: ergonomic defaults and actionable errors.
  - Control API: stable versioned endpoints and ownership checks.
  - Ingress router: host/path mapping + deterministic fallback responses.
- CLI standards:
  - `clap` derive for commands/flags/env wiring.
  - `miette` diagnostics for all command failures (`code`, `help`, and chained source).
- Status UX:
  - keep plain output mode for scripting, add `ratatui` live mode for operators.
  - live mode minimum widgets: requests/sec sparkline, last 5 requests, tunnel latency p99.
- Runtime instrumentation rule applies in MVP:
  - all spawned async tasks include tracing span fields `task_name` and `parent_id`; when no parent span exists, emit `parent_id="root"`.
- Governance baseline:
  - bootstrap ADR structure so architectural decisions are recorded before scale.
  - enforce red-line rules from day one to avoid “temporary exceptions” becoming permanent.
- Favor simplicity in persistence for MVP:
  - durable token and tunnel metadata,
  - bounded in-memory active session table,
  - defer advanced replay indexing until adoption requires it.

## Work breakdown (issue-sized)
### Product + Engineering
- [x] Define MVP command UX and help text conventions. (done 2026-02-13, commit 28e7477eb4945d7b3ee58b6532ce50d47eb6710e, tests: `cargo test` pass)
- [x] Implement control API v1 for tunnel lifecycle and token validation. (done 2026-02-13, commit 8935c31e4f63229f0e5c7a1d69a4e7507a764f7f, tests: `cargo test` pass)
- [x] Implement ingress route resolution (host/path/tcp) and offline tunnel behavior. (done 2026-02-13, commit 6fe50725da92d3753498c9dac09300ab42ac1713, tests: `cargo test` pass)
- [x] Add endpoint policy module (naming rules, collision behavior, ownership). (done 2026-02-13, commit 6196ddc1c8d803d61873469a4d9eb4ee915162a9, tests: `cargo test` pass)
- [x] Add dev deployment artifacts (Dockerfile + compose + sample env). (done 2026-02-13, commit 82eaaf6a8adf9783f06a3cf5ef0b63f1aed77c8c, tests: `cargo test` pass)
- [x] Wire CLI parser with `clap` derive and command-specific config validation. (done 2026-02-13, commit 00a4445db283a955356f9c6a48a9af4403464309, tests: `cargo test` pass)
- [x] Introduce MVP error taxonomy implementing `miette::Diagnostic` for operator-facing commands. (done 2026-02-13, commit ea49c8deeb9775df22e3ccd95167853c45dae178, tests: `cargo test` pass)
- [x] Implement `ratatui` live status dashboard with fallback non-interactive output mode. (done 2026-02-13, commit 8149d6e2f63824d218355291e74c4806c1e0bec3, tests: `cargo test` pass)
- [x] Add span instrumentation wrapper for all `tokio::spawn` callsites with `task_name` and `parent_id`. (done 2026-02-13, commit 3b2ba958e1b6e1ed8a23a4a27c111256546dad5d, tests: `cargo test` pass)
- [x] Create `docs/adr/` structure and initial ADR index for core architecture choices. (done 2026-02-13, commit 2baff72ac036f4b36fa80b0f36a3e68fa50e0ed8, tests: `cargo test` pass)
- [x] Add root `RED_LINES.md` and CI/PR checklist hook for red-line enforcement. (done 2026-02-13, commit f7e41222509dbef0c65f9c334dc08a4e45b1becf, tests: `cargo test` pass)
- [x] Add feature profile wiring (`production`, `debug`, `chaos`, `introspection`) with validation. (done 2026-02-13, commit d100a45128b3eb7d246bc0672b386d11a3e6b682, tests: `cargo test` pass)

### Testing & Quality
- [x] E2E quickstart test: create tunnel and verify public-to-local HTTP flow. (done 2026-02-13, commit ecefc33e204976e555efd746270d81f744f702f7, tests: `cargo test` pass)
- [x] Auth tests for invalid token, revoked token, and expired token behavior. (done 2026-02-13, commit 659335d4cf54ed41b263952dbd20ee9a48802743, tests: `cargo test` pass)
- [x] Reconnect storm smoke test with bounded retry assertions. (done 2026-02-13, commit dd73f85a8e487456a76d139ed3b490afde26a9f1, tests: `cargo test` pass)
- [x] API contract tests for lifecycle endpoints. (done 2026-02-13, commit 4e91439600462a086ad09ee1da809de37f093c03, tests: `cargo test` pass)
- [x] CLI snapshot tests for `miette` output (error code + help text present). (done 2026-02-13, commit 5e91398bb6820834d72251b8b596a8434ccd26b1, tests: `cargo test` pass)
- [x] Status UX tests for TUI widget rendering and non-TUI fallback behavior. (done 2026-02-13, commit 8149d6e2f63824d218355291e74c4806c1e0bec3, tests: `cargo test --test status_output` pass)
- [x] Telemetry test ensuring spawned task spans include required metadata fields. (done 2026-02-13, commit 3b2ba958e1b6e1ed8a23a4a27c111256546dad5d, tests: `cargo test --test spawn_instrumentation` pass)
- [x] CI check verifies `RED_LINES.md` checklist gate is present for PR review templates/workflow. (done 2026-02-13, commit f7e41222509dbef0c65f9c334dc08a4e45b1becf, tests: `cargo test --test red_lines_enforcement` pass)

### Documentation
- [x] Add one-minute quickstart. (done 2026-02-13, commit 023e4b2430d73f333ad681cf899b1832e4df516b, tests: `cargo test` pass)
- [x] Add self-host deployment guide. (done 2026-02-13, commit 56c3e08ed1fb28a85c99e7303571248bae930dba, tests: `cargo test` pass)
- [x] Add troubleshooting matrix (DNS/TLS/auth/connectivity). (done 2026-02-13, commit b6927ea65f7c361976e2a9bd097960eca3f61767, tests: `cargo test --test troubleshooting_matrix_doc` pass)
- [x] Document feature profiles and intended runtime behavior per profile. (done 2026-02-13, commit 8408c5a0aee940e2bb101534ef0a2e6a3c2b23fb, tests: `cargo test --test feature_profiles_doc` pass)
- [x] Publish ADR authoring guide and update policy. (done 2026-02-13, commit 2b0f0a195ea1522d451b61db128c9b24ec1d44fa, tests: `cargo test --test adr_authoring_guide --test adr_structure` pass)

## Dependencies
- **Internal dependencies**
  - Phase 00 remains independently shippable and consumes Phase 01/02 runtime primitives only through stable adapters after compatibility tests pass.
- **External dependencies**
  - `clap` (`derive`) for CLI shape and validation.
  - `miette` + `thiserror` for actionable user/operator diagnostics.
  - `ratatui` for live status dashboard mode.
  - `tracing` + `tracing-subscriber` for mandatory task-span instrumentation.

## Decisions (CTO, 2026-02-13)
- Custom domains are not in MVP scope; deliver in immediate post-MVP (Phase 02 beta milestone).
- Agent auto-upgrade is not required for MVP; ship manual upgrade flow plus `grip upgrade check`.
- Migration compatibility priorities are fixed:
  - P0: CLI workflow compatibility (`login`, `http`, `tcp`, `status`, `logout`) and common flag aliases.
  - P1: Control API lifecycle compatibility (`create/list/delete`, token lifecycle).
  - P2: Webhook/dev-tooling compatibility after MVP stability gates pass.
- `grip status` defaults to non-interactive output; live `ratatui` mode is opt-in via `--live`.
- Profile default policy is fixed:
  - `production` is default profile for normal runs.
  - `debug`, `chaos`, and `introspection` are opt-in only.
  - Profile resolution precedence is fixed: `--profile` > `GRIP_PROFILE` > config file > `production`.
- MVP reconnect policy is fixed:
  - reconnect uses exponential backoff with jitter (base `250ms`, max interval `30s`)
  - after `12` consecutive reconnect failures, agent enters terminal `NeedsAttention` state until manual user action
  - `grip status` must surface current retry attempt, next retry delay, and last failure reason

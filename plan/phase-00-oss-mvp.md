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

### Definition of Done
- [ ] CLI supports `login`, `http`, `tcp`, `status`, and `logout` commands.
- [ ] Edge exposes minimal control API for tunnel lifecycle (`create/list/delete`) and token validation.
- [ ] Endpoint strategy documented: default wildcard domain + custom domain path.
- [ ] TLS strategy documented and runnable in dev/staging (self-signed or proxy-terminated).
- [ ] Quickstart and troubleshooting docs validated by a clean-machine test.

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
- Favor simplicity in persistence for MVP:
  - durable token and tunnel metadata,
  - bounded in-memory active session table,
  - defer advanced replay indexing until adoption requires it.

## Work breakdown (issue-sized)
### Product + Engineering
- [ ] Define MVP command UX and help text conventions.
- [ ] Implement control API v1 for tunnel lifecycle and token validation.
- [ ] Implement ingress route resolution (host/path/tcp) and offline tunnel behavior.
- [ ] Add endpoint policy module (naming rules, collision behavior, ownership).
- [ ] Add dev deployment artifacts (Dockerfile + compose + sample env).

### Testing & Quality
- [ ] E2E quickstart test: create tunnel and verify public-to-local HTTP flow.
- [ ] Auth tests for invalid token, revoked token, and expired token behavior.
- [ ] Reconnect storm smoke test with bounded retry assertions.
- [ ] API contract tests for lifecycle endpoints.

### Documentation
- [ ] Add one-minute quickstart.
- [ ] Add self-host deployment guide.
- [ ] Add troubleshooting matrix (DNS/TLS/auth/connectivity).

## Open questions
- Should custom domains be in MVP or immediate post-MVP?
- Is auto-upgrade path needed for agent binaries at MVP?
- Which compatibility affordances matter most to migrating ngrok users (CLI flags, API shape, webhook/dev tooling)?

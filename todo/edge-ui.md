# Edge UI TODO

## Goal

Provide an operator-facing web UI on the edge service to view, create, and delete tunnels with high density, low friction, and strong safety rails.

## Design Principles

- [x] Optimize for operators: dense data tables, fast actions, minimal navigation.
- [x] Prioritize clarity over decoration: neutral palette, semantic color only for status and risk.
- [x] Make dangerous actions hard to do accidentally.
- [x] Keep single-binary deployment ergonomics for self-hosted operators.

## Architecture Decision (MVP)

- [x] Delivery model: static SPA bundled and served by `grip-edge` (Option B).
- [x] Frontend stack: Vite + TypeScript SPA (`React` preferred; `Vue`/`Svelte` acceptable if team decides otherwise).
- [x] Serve bundled assets from edge at `/ui` with SPA fallback routing.
- [x] Keep browser isolated from raw control-plane token handling via BFF adapter.

## Execution Plan (Implementation Order)

1. Lock architecture to `SPA + BFF`:
   - UI served at `/ui`
   - UI backend adapter served at `/ui/api/*`
   - browser does not call raw control-token endpoints directly
2. Add frontend workspace `ui/`:
   - Vite + TypeScript
   - build outputs to `ui/dist`
3. Embed and serve frontend from `grip-edge`:
   - `/ui` returns embedded `index.html`
   - `/ui/assets/*` returns embedded static files
   - client-side route fallback returns `index.html`
4. Implement UI session/auth endpoints:
   - `POST /ui/api/session/login`
   - `POST /ui/api/session/logout`
   - `GET /ui/api/session/whoami`
5. Implement tunnel adapter endpoints on `/ui/api/tunnels`:
   - proxy to existing control API contract
   - enforce `Idempotency-Key` on mutating calls
6. Build operator UX:
   - dense tunnel table + silent polling
   - create tunnel drawer
   - typed-confirmation delete modal
7. Hardening pass:
   - security controls (CSRF, headers, rate limiting)
   - metrics/logging
   - integration + E2E tests
   - docs updates

## Library Choices (Embedding + Frontend)

- [x] Rust embedding/serving:
  - `rust-embed` for bundling `ui/dist` into the edge binary
  - `mime_guess` for asset content-type mapping
  - `axum-extra` for cookie/session extraction and setting
  - `tower-http` for security headers and optional compression
- [x] Frontend stack:
  - `React` + `TypeScript` + `Vite`
  - `@tanstack/react-query` for polling/cache/state sync
  - `@tanstack/react-table` for dense operator table UX
  - `react-hook-form` + `zod` for create-form validation and ULID checks

## Auth + Session Model (BFF)

- [x] UI login flow exchanges bearer token for secure session on edge adapter.
- [x] Use `HttpOnly` secure cookie for session. Do not store token in `localStorage`.
- [x] Add CSRF protection for mutating endpoints when cookie auth is enabled.
- [x] Add `/ui/api/session` endpoints (`login`, `logout`, `whoami`) for explicit UI auth lifecycle.
- [x] Enforce session timeout and clear logout behavior.

## Primary Layout

- [x] Full-width dashboard shell with top header and main tunnel table.
- [x] Header left: branding/title (`Edge UI`).
- [x] Header right:
  - auto-refresh toggle (`ON/OFF`)
  - manual refresh icon button
  - user identity + logout action
- [x] Main page header:
  - title (`Tunnels`)
  - total tunnel count badge
  - primary action button (`+ Create Tunnel`)
- [x] Global toast/snackbar layer for API success/error feedback (`CONTROL_*` mapping).
- [x] Toast behavior policy:
  - success toasts auto-dismiss (about 4s)
  - error toasts require manual dismiss and support copyable error code

## Tunnel Table Spec

- [x] Use a single dense table view (no card layout) for high scan speed.
- [x] Add client-side text filter above table (`name`, `id`, `protocol`, `port`).
- [x] Required columns:
  - `Status` (do not rely on color alone: color + icon + label)
  - `Name` (bold primary label)
  - `ID` (monospace, truncated, hover copy action)
  - `Protocol + Port` (compact combined cell, ex: `HTTP -> 8080`)
  - `Public URL` (open link + copy action)
  - `Actions` (kebab menu or delete icon)
- [x] Support sorting by `name` and `protocol`. Add `created_at` sort once field exists.
- [x] Empty state when no tunnels:
  - centered guidance panel
  - `Create your first tunnel` CTA
  - secondary docs link (`Read the tunneling guide`)
- [x] Loading behavior:
  - skeleton rows on first load
  - silent background refresh (no disruptive spinner) for polling updates

## Create Tunnel UX

- [x] Implement create flow in right-side drawer (not full-page navigation).
- [x] Keep table visible while drawer is open to preserve context.
- [x] Focus/keyboard behavior:
  - auto-focus `Name` on open
  - `Esc` closes drawer
  - `Enter` submits when form is valid
- [x] Form controls:
  - `Name` text input (required)
  - `Protocol` segmented control (`HTTP` / `TCP`)
  - `Destination Port` numeric input with helper text (`1-65535`)
  - `Tunnel ID` field under `Advanced Settings` accordion
- [x] Validation:
  - inline errors on blur and submit
  - disable submit until required fields are valid
  - ULID format validation for optional `tunnel_id`
- [x] Actions: `Cancel` + `Create Tunnel`.

## Delete Tunnel UX (Safety-Critical)

- [x] Trigger delete from row action control.
- [x] Show blocking confirmation modal with high-risk visual treatment.
- [x] Modal copy must state explicit impact:
  - active connections are dropped immediately
  - include tunnel-specific routing context (for example, `HTTP -> 8080`)
- [x] Require typed confirmation matching exact tunnel name before enabling delete.
- [x] Evaluate anti-bypass guard for confirmation input (for example, restrict paste) while preserving accessibility expectations.
- [x] Keep delete non-optimistic; complete only after API success response.

## API + Backend Tasks

- [x] Keep using existing control API contracts:
  - `GET /v1/tunnels`
  - `POST /v1/tunnels`
  - `DELETE /v1/tunnels/:tunnel_id`
  - `GET /v1/tokens/validate`
- [x] Add UI adapter routes under `/ui/api/*` so browser only calls BFF routes.
- [x] Ensure all mutating calls set `Idempotency-Key`.
- [x] Propagate stable error envelope details to UI:
  - `error.code`
  - `error.message`
  - `error.help`
- [x] Add CORS only if UI origin is split from edge origin.

## Refresh + Interaction Model

- [x] Poll tunnel list every 5-10s (default `5s`) when auto-refresh is enabled.
- [x] Manual refresh always available and debounced.
- [x] Reconcile updates by row key (`tunnel_id`) to avoid table flicker.
- [x] Show `last updated` timestamp in UI header.

## Accessibility (A11y)

- [x] Ensure keyboard-only navigation across table, drawer, modal, and action menus.
- [x] Ensure status semantics are available via text labels/ARIA, not color only.
- [x] Ensure focus trap in drawer/modal and restore focus to trigger element on close.
- [x] Validate contrast for status, warning, and destructive action states.

## Observability + Ops

- [x] Structured logs for UI actions:
  - `ui.tunnel.list`
  - `ui.tunnel.create`
  - `ui.tunnel.delete`
  - `ui.session.login`
  - `ui.session.logout`
- [x] Metrics:
  - `ui_requests_total{route,status}`
  - `ui_actions_total{action,status}`
- [x] Keep `/healthz` behavior stable and include UI adapter readiness.
- [x] Document reverse-proxy and TLS deployment path for `/ui`.

## Security

- [x] Sanitize/escape all user-visible values.
- [x] Add per-token or per-owner rate limiting for create/delete.
- [x] Add audit trail fields for destructive actions (`owner_id`, `tunnel_id`, `idempotency_key`).
- [x] Prevent clickjacking for UI pages (`X-Frame-Options`/CSP strategy).

## Testing

- [x] Unit tests:
  - form validation
  - ULID validation
  - error envelope to toast mapping
- [x] Integration tests:
  - list/create/delete happy paths
  - auth failure (`401`/`403`) handling
  - idempotency conflict behavior (`409`)
- [x] E2E smoke:
  - login to `/ui`
  - create tunnel
  - verify table row + copy actions
  - delete tunnel with typed confirmation

## Documentation

- [x] Add `docs/edge-ui.md`:
  - architecture (SPA + BFF)
  - session/auth model
  - user workflows
  - screenshots
- [x] Update `docs/self-host-deployment-guide.md` to include `/ui` exposure and auth notes.
- [x] Update `docs/troubleshooting-matrix.md` with UI-specific failure cases.

## Milestones

- [x] Milestone 1: SPA shell + secure login/session + read-only tunnel table.
- [x] Milestone 2: Create drawer and delete confirmation modal wired end-to-end.
- [x] Milestone 3: Hardening pass (security headers, metrics/logs, docs, full tests).

## Definition of Done

- [x] Single `grip-edge` deploy serves `/ui` and `/ui/api/*` reliably.
- [x] Tunnel list/create/delete flows work with existing control API v1 contracts.
- [x] Destructive operations require explicit typed confirmation.
- [x] Auth/session avoids `localStorage` token persistence.
- [x] Test suite covers critical happy path and failure-path behavior.

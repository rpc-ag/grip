# Edge UI (SPA + BFF) Architecture

This document defines the Edge UI architecture, auth/session model, and core operator workflows for the MVP.

## Goals

- Provide an operator-facing dashboard for tunnel lifecycle operations (`list`, `create`, `delete`).
- Keep deployment simple: single `grip-edge` binary serves both API and UI.
- Preserve operator safety for destructive actions and failure handling.

## Architecture

### Runtime topology

- `grip-edge` serves:
  - UI shell and assets under `/ui` and `/ui/assets/*`
  - UI adapter endpoints under `/ui/api/*`
  - existing control endpoints under `/v1/*`
- UI static assets are embedded in the binary from `ui/dist`.
- SPA routing fallback returns `index.html` for non-asset `/ui/*` routes.

### UI adapter contract

The browser-facing adapter lives under `/ui/api`:

- `POST /ui/api/session/login`
- `POST /ui/api/session/logout`
- `GET /ui/api/session/whoami`
- `GET /ui/api/tokens/validate`
- `GET /ui/api/tunnels`
- `POST /ui/api/tunnels`
- `DELETE /ui/api/tunnels/:tunnel_id`

### Current implementation status

- Implemented:
  - embedded UI hosting at `/ui`
  - session endpoints and CSRF token issuance
  - UI tunnel adapter routes with idempotency handling
  - session-cookie auth on UI adapter routes (`/ui/api/tunnels`, `/ui/api/tokens/validate`)
  - clickjacking protection headers for UI pages
  - per-owner mutation rate limiting for create/delete
  - UI metrics exported on `/metrics` (`ui_requests_total`, `ui_actions_total`)
  - structured UI action logs and delete audit trail fields
- Planned next:
  - full operator dashboard UX (table, drawer, modal, polling controls)

## Session and Auth Model

### Session lifecycle

1. UI login:
   - Client calls `POST /ui/api/session/login` with `Authorization: Bearer <token>`.
   - Server returns:
     - `Set-Cookie: grip_ui_session=...; HttpOnly; SameSite=Lax; Path=/ui/api; Max-Age=43200`
     - `csrf_token` in JSON response.
2. Session check:
   - Client calls `GET /ui/api/session/whoami` to resolve active session + CSRF token.
3. Logout:
   - Client calls `POST /ui/api/session/logout`.
   - Server clears `grip_ui_session` cookie.

### Cookie and CSRF behavior

- Session cookie is `HttpOnly`.
- `Secure` flag is set when `X-Forwarded-Proto=https` is present.
- CSRF header for mutating cookie-authenticated routes:
  - `X-Grip-Csrf-Token: <csrf_token>`

### Error envelope

UI adapter responses use stable API error envelope fields:

- `error.code`
- `error.message`
- `error.help`

This allows deterministic toast/message mapping in the UI.

## Operator Workflows

### 1. Open UI and verify identity

1. Operator opens `/ui`.
2. UI checks session with `/ui/api/session/whoami`.
3. If unauthorized, UI prompts login flow and obtains session cookie + CSRF token.

### 2. List tunnels

1. UI fetches `GET /ui/api/tunnels`.
2. Render dense table rows keyed by `tunnel_id`.
3. Surface API failures with global error toasts using `error.code`.

### 3. Create tunnel

1. Operator opens create drawer.
2. UI validates form fields (`name`, `protocol`, `destination_port`, optional `tunnel_id`).
3. UI sends `POST /ui/api/tunnels` (with idempotency key and CSRF header where required).
4. UI updates table and emits success or actionable error toast.

### 4. Delete tunnel (safety-critical)

1. Operator triggers delete from row action.
2. UI shows confirmation modal with typed-name requirement.
3. UI sends `DELETE /ui/api/tunnels/:tunnel_id`.
4. UI waits for API success before removing row (non-optimistic delete).

## Observability Notes

- UI action logs emitted:
  - `ui.tunnel.list`
  - `ui.tunnel.create`
  - `ui.tunnel.delete`
  - `ui.session.login`
  - `ui.session.logout`
- Destructive delete audit trail includes:
  - `owner_id`
  - `tunnel_id`
  - `idempotency_key`

## Screenshots

Add screenshots here as implementation reaches milestone-complete UI states.

- `docs/assets/edge-ui/01-login.png` (session login view)
- `docs/assets/edge-ui/02-tunnels-table.png` (dense tunnel table)
- `docs/assets/edge-ui/03-create-drawer.png` (create tunnel drawer)
- `docs/assets/edge-ui/04-delete-confirmation.png` (typed confirmation modal)

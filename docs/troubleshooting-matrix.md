# Troubleshooting Matrix (MVP)

This matrix covers the MVP shared wildcard flow and single-node self-host setup.

## Scope and assumptions

- MVP supports shared wildcard endpoints only; custom domains are out of scope.
- Control API is available at `http://127.0.0.1:8787` in local/self-host compose examples.
- Use `grip status` default output first, then `grip status --live` when deeper diagnosis is needed.

## Clean-machine prerequisites

- Clean checkout of this repository; run commands from repository root.
- Docker with Compose support (for self-host log checks)
- `curl`
- `dig` (`dnsutils` or `bind-utils` package)
- `openssl`
- Rust toolchain (`cargo`) for CLI status checks

## Matrix

| Area | Symptom | Verify | Likely cause | Remediation |
|---|---|---|---|---|
| DNS | Public URL does not resolve | `dig +short <public-host>` | Wrong/stale DNS record or incorrect host from tunnel output | Re-check tunnel host from `GET /v1/tunnels`; use the assigned shared wildcard host for MVP |
| TLS | Browser/agent reports handshake or certificate error | `openssl s_client -connect <public-host>:443 -servername <public-host>` | TLS termination missing/misconfigured, cert does not match SNI | Configure proxy-terminated TLS for the public host and ensure certificate/SAN alignment |
| Auth | Control API returns `401`/`403` | `curl -sS -H "Authorization: Bearer <token>" http://127.0.0.1:8787/v1/tokens/validate` | Missing, revoked, expired, or mismatched token/owner | Re-authenticate (`grip login`), rotate token, retry tunnel create/list/delete |
| Connectivity | Tunnel exists but requests fail or show unavailable | `curl -sS http://127.0.0.1:8787/healthz` and `curl -sS http://127.0.0.1:<local-port>/` | Edge unavailable, local service down, or tunnel offline | Restore edge/service availability, then confirm with `grip status` and `grip status --live` |
| UI Shell | `/ui` returns `404`/`5xx` or blank page | `curl -i -sS http://127.0.0.1:8787/ui` and `curl -i -sS http://127.0.0.1:8787/ui/assets/app.js` | UI bundle missing, wrong proxy route for `/ui`, or stale cache | Ensure edge binary includes embedded `ui/dist`; proxy `/ui` and `/ui/assets/*` to edge; clear browser cache |
| UI Session | `/ui/api/session/whoami` returns `401` (`CONTROL_SESSION_*`) | `curl -i -sS -X POST -H "Authorization: Bearer <token>" http://127.0.0.1:8787/ui/api/session/login` then `curl -i -sS --cookie "<cookie>" http://127.0.0.1:8787/ui/api/session/whoami` | Missing/expired/invalid UI session cookie | Re-login via `/ui/api/session/login`; verify reverse proxy preserves cookie headers and HTTPS forwarding |
| UI Security | Mutating UI calls return `403` (`CONTROL_CSRF_TOKEN_*`) | `curl -i -sS -X POST --cookie "<cookie>" -H "X-Grip-Csrf-Token: <token>" .../ui/api/tunnels` | Missing/incorrect CSRF header for cookie-authenticated mutation | Read `csrf_token` from `login`/`whoami` response and pass `X-Grip-Csrf-Token` on every `POST`/`DELETE` |
| UI CORS | Browser blocks `/ui/api/*` with CORS error | Check response headers for `access-control-allow-origin` and server env `GRIP_UI_CORS_ALLOW_ORIGINS` | Split-origin UI without allowlist configuration | For split origin, set `GRIP_UI_CORS_ALLOW_ORIGINS=<ui-origin>`; keep same-origin UI when possible |
| UI Rate Limit | UI create/delete returns `429` (`CONTROL_RATE_LIMITED`) | Inspect response envelope `error.code` and request burst frequency | Per-owner mutation rate limit exceeded | Backoff/retry with jitter, reduce burst behavior, and avoid duplicate mutation submissions |

## Focused playbooks

### DNS mismatch or NXDOMAIN

1. Confirm edge health:

```bash
curl -sS http://127.0.0.1:8787/healthz
```

2. List active tunnels and copy host value:

```bash
curl -sS \
  -H "Authorization: Bearer dev-token" \
  http://127.0.0.1:8787/v1/tunnels
```

3. Resolve that exact host:

```bash
dig +short <public-host>
```

If DNS does not resolve, do not switch to a custom domain in MVP; fix shared wildcard DNS/proxy mapping first.

### TLS handshake failures

1. Inspect server certificate/SNI path:

```bash
openssl s_client -connect <public-host>:443 -servername <public-host>
```

2. Validate cert chain/hostname match.
3. Ensure the edge is behind a TLS terminator with the expected certificate.

### Auth failures (`401`/`403`)

1. Validate token directly:

```bash
curl -sS \
  -H "Authorization: Bearer dev-token" \
  http://127.0.0.1:8787/v1/tokens/validate
```

2. Retry lifecycle operations:

```bash
curl -sS \
  -H "Authorization: Bearer dev-token" \
  http://127.0.0.1:8787/v1/tunnels
```

If validation fails, create/rotate credentials and re-run `grip login`.

### Connectivity and offline tunnel behavior

1. Verify local app responds:

```bash
curl -sS http://127.0.0.1:3000/
```

2. Verify edge + status surfaces:

```bash
curl -sS http://127.0.0.1:8787/healthz
cargo run --bin grip -- status
cargo run --bin grip -- status --live
```

3. Check container logs when self-hosted:

```bash
docker compose logs -f grip-edge
```

If reconnect loops persist, inspect current retry attempt/next delay and last failure reason in status output.

### UI shell does not load

1. Verify edge health and UI route:

```bash
curl -sS http://127.0.0.1:8787/healthz
curl -i -sS http://127.0.0.1:8787/ui
curl -i -sS http://127.0.0.1:8787/ui/assets/app.js
```

2. If `/ui` is proxied, confirm `/ui` and `/ui/assets/*` are forwarded to `grip-edge`.
3. If response is stale or partial, clear browser cache and reload.

### UI session and CSRF failures (`401`/`403`)

1. Login and capture cookie + CSRF token:

```bash
curl -i -sS -X POST \
  -H "Authorization: Bearer dev-token" \
  http://127.0.0.1:8787/ui/api/session/login
```

2. Verify session:

```bash
curl -i -sS \
  --cookie "grip_ui_session=<session-id>" \
  http://127.0.0.1:8787/ui/api/session/whoami
```

3. For mutating calls, include `X-Grip-Csrf-Token` from login/whoami response.

If session failures happen only behind TLS proxy, verify `X-Forwarded-Proto` is forwarded as `https`.

### UI CORS and rate-limit failures

1. For split-origin deployments, configure:

```bash
export GRIP_UI_CORS_ALLOW_ORIGINS="https://ui.example.com"
```

2. For `CONTROL_RATE_LIMITED`, apply client backoff and avoid repeated create/delete retries within a short window.

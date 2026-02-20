# Self-Host Deployment Guide (MVP)

This guide covers single-node self-host deployment for `grip-edge`.

For hardened production rollout (systemd + Caddy wildcard DNS/TLS), use:

- `docs/production-deployment-guide.md`

## Scope

- MVP single-node deployment
- Shared wildcard endpoint flow (no custom domains in MVP)
- Control API lifecycle usage (`create/list/delete`) and token validation

## Option A: Docker Compose (recommended)

1. Create runtime environment:

```bash
cp .env.sample .env
```

2. Start the service:

```bash
docker compose up --build -d
```

3. Verify edge health and auth:

```bash
curl -sS http://127.0.0.1:8787/healthz

curl -sS \
  -H "Authorization: Bearer dev-token" \
  http://127.0.0.1:8787/v1/tokens/validate
```

4. Verify UI exposure and UI auth lifecycle:

```bash
# UI shell
curl -sSI http://127.0.0.1:8787/ui

# Login: bearer token -> HttpOnly session cookie + csrf_token in JSON body
curl -i -sS -X POST \
  -H "Authorization: Bearer dev-token" \
  http://127.0.0.1:8787/ui/api/session/login
```

UI auth notes:

- Browser UI should call `/ui/api/*` only (BFF adapter), not raw `/v1/*` control endpoints.
- Session is stored in `HttpOnly` cookie (`grip_ui_session`), not `localStorage`.
- Mutating UI API requests (`POST`/`DELETE`) must include `X-Grip-Csrf-Token`.

5. Create, list, and delete a tunnel:

```bash
curl -sS \
  -H "Authorization: Bearer dev-token" \
  -H "Idempotency-Key: selfhost-create-1" \
  -H "Content-Type: application/json" \
  -d '{"name":"selfhost","protocol":"http","destination_port":3000}' \
  http://127.0.0.1:8787/v1/tunnels

curl -sS \
  -H "Authorization: Bearer dev-token" \
  http://127.0.0.1:8787/v1/tunnels

curl -sS -X DELETE \
  -H "Authorization: Bearer dev-token" \
  -H "Idempotency-Key: selfhost-delete-1" \
  http://127.0.0.1:8787/v1/tunnels/<tunnel-id>
```

6. Simulate edge-to-local forwarding:

```bash
curl -sS \
  -H "Host: <tunnel-id>.grip.local" \
  http://127.0.0.1:8787/healthz?source=self-host
```

7. Stop deployment:

```bash
docker compose down
```

## Option B: Native binary

1. Build:

```bash
cargo build --release --bin grip-edge
```

2. Start:

```bash
GRIP_EDGE_LISTEN_ADDR=0.0.0.0:8787 \
GRIP_SEED_OWNER_ID=dev-owner \
GRIP_SEED_TOKEN=dev-token \
./target/release/grip-edge
```

Use the same health and control API verification commands from Option A.

For native deployment behind a reverse proxy:

- Expose `/ui` and `/ui/api/*` on the same origin as `/v1/*`.
- Forward `X-Forwarded-Proto` so secure cookie behavior can detect HTTPS.

## Required environment variables

- `GRIP_EDGE_LISTEN_ADDR`
- `GRIP_EDGE_PORT` (compose mapping)
- `GRIP_SEED_OWNER_ID`
- `GRIP_SEED_TOKEN`
- `GRIP_TUNNEL_FORWARD_HOST` (host/IP that edge uses for local tunnel forwarding)
- `GRIP_TUNNEL_BASE_DOMAIN` (base domain used for `<tunnel-id>.grip.local` routing)

## Operational checks

- Stream logs:

```bash
docker compose logs -f grip-edge
```

- Verify status surface:

```bash
cargo run --bin grip -- status
cargo run --bin grip -- status --live
```

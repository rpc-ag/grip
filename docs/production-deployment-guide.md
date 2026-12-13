# Production Deployment Guide (Systemd + Caddy Wildcard)

This guide documents a production deployment pattern for `grip-edge` using:

- native `grip-edge` binary managed by `systemd`
- Caddy for TLS termination and wildcard subdomain routing
- Caddy HTTP/2 cleartext (`h2c`) upstream to preserve gRPC semantics
- wildcard DNS so `<tunnel-id>.<base-domain>` resolves automatically

## Scope

- One edge node on Linux (repeatable pattern for multiple nodes behind an LB).
- Shared wildcard endpoint routing (`<tunnel-id>.<base-domain>`).
- Control API served from the same public base domain.

## Architecture

- `grip-edge` listens on loopback (`127.0.0.1:8787`).
- Caddy listens on `:80/:443` and reverse proxies to `127.0.0.1:8787`.
- Public hostnames:
  - `grip.example.com` for control API (`/v1/...`) and health checks.
  - `*.grip.example.com` for tunnel forwarding.
- `GRIP_TUNNEL_BASE_DOMAIN` must match the wildcard base domain (`grip.example.com` in this example).
- For gRPC, the local upstream service must accept HTTP/2 cleartext (`h2c`) on its configured port.

## Prerequisites

- Linux host with `systemd`.
- Domain name and DNS control.
- Open inbound ports `80/tcp` and `443/tcp` to the Caddy host.
- `grip-edge` binary built and installed at `/usr/local/bin/grip-edge`.

## Deploy using local settings

Keep deployment-specific host, domain, and credentials in the ignored local
`.env` file. Set `DEPLOY_SERVER`, `DEPLOY_CONTROL_DOMAIN`,
`DEPLOY_TUNNEL_BASE_DOMAIN`, and `CLOUDFLARE_API_TOKEN` with DNS edit access
for the zone, then run from the repository root:

```bash
make deploy
```

This builds a Linux x86_64 edge binary, installs `grip-edge` and Caddy,
configures wildcard TLS through Cloudflare DNS, enables both systemd services,
and checks the control hostname over HTTPS. `make deploy-prod` remains an
alias. The edge binds to `127.0.0.1:8787`; Caddy preserves the tunnel Host
header and serves the control hostname plus one-label wildcard hosts. Create
DNS records for the control hostname and `*.<DEPLOY_TUNNEL_BASE_DOMAIN>` that
point to the edge server. A production seed token is generated once and stored
with owner-only permissions in `.deploy/grip-seed-token`; keep that file
private. You can instead set `GRIP_SEED_TOKEN` to your own value in `.env`.

## 1. Install Binary and Runtime User

```bash
sudo install -d -m 0755 /etc/grip /var/lib/grip
sudo useradd --system --home /var/lib/grip --shell /usr/sbin/nologin grip || true
sudo chown -R grip:grip /var/lib/grip /etc/grip

# build and install
cargo build --release --bin grip-edge
sudo install -m 0755 target/release/grip-edge /usr/local/bin/grip-edge
```

## 2. Configure `grip-edge` Environment

Use the example file in this repo:

- `deploy/systemd/grip-edge.env.example`

Install it:

```bash
sudo cp deploy/systemd/grip-edge.env.example /etc/grip/grip-edge.env
sudo chown grip:grip /etc/grip/grip-edge.env
sudo chmod 0640 /etc/grip/grip-edge.env
```

Required values to review:

- `GRIP_SEED_TOKEN`: set to a strong secret token.
- `GRIP_TUNNEL_BASE_DOMAIN`: set to your real base domain (for example `grip.example.com`).
- `GRIP_TUNNEL_FORWARD_HOST`: host/IP reachable by edge for relay forwarding.

## 3. Install `systemd` Service

Use the provided unit:

- `deploy/systemd/grip-edge.service`

Install and start:

```bash
sudo cp deploy/systemd/grip-edge.service /etc/systemd/system/grip-edge.service
sudo systemctl daemon-reload
sudo systemctl enable --now grip-edge
sudo systemctl status grip-edge --no-pager
```

Logs:

```bash
sudo journalctl -u grip-edge -f
```

## 4. Configure Wildcard DNS

Create DNS records for your edge public IP:

- `A grip.example.com -> <EDGE_PUBLIC_IP>`
- `A *.grip.example.com -> <EDGE_PUBLIC_IP>`

If IPv6 is used, add matching `AAAA` records.

Validate:

```bash
dig +short grip.example.com
dig +short foo.grip.example.com
```

## 5. Configure Caddy for Base + Wildcard Hosts

Use the provided example:

- `deploy/caddy/Caddyfile.production.example`

Install as `/etc/caddy/Caddyfile` and adapt:

- domain names (`grip.example.com`)
- ACME email
- DNS provider plugin/settings for wildcard certificates

Restart Caddy:

```bash
sudo systemctl reload caddy || sudo systemctl restart caddy
sudo systemctl status caddy --no-pager
```

### UI Reverse-Proxy and TLS Notes (`/ui`, `/ui/api`)

- Serve the UI and UI API on the same TLS origin as control API (for example `https://grip.example.com`).
- Keep `/ui` and `/ui/api/*` on the same proxy target as `/v1/*` (`127.0.0.1:8787`).
- Preserve forwarded proto so secure UI cookie handling can detect HTTPS:
  - `X-Forwarded-Proto: https`
- If you intentionally split UI origin, set:
  - `GRIP_UI_CORS_ALLOW_ORIGINS=https://ui.example.com`

Example Caddy pattern (same-origin UI/API):

```caddyfile
grip.example.com {
    @ssh_websocket path_regexp ssh_websocket ^/v1/ssh-shares/[^/]+/(agent|connect)$
    reverse_proxy @ssh_websocket 127.0.0.1:8787 {
      header_up X-Grip-Original-Host {http.request.host}
    }

    reverse_proxy 127.0.0.1:8787 {
    header_up Host {http.request.host}
    header_up X-Forwarded-Host {http.request.host}
    header_up X-Grip-Original-Host {http.request.host}
    header_up X-Forwarded-Proto {scheme}
    header_up X-Forwarded-For {remote_host}
    transport http {
      versions h2c
    }
  }
}
```

The edge forwards requests with `application/grpc` over HTTP/2 cleartext and
preserves response trailers such as `grpc-status`. gRPC-Web and TLS between
the edge and the local upstream are not supported yet.

## 6. Verify End-to-End

Health and token validation through public base domain:

```bash
curl -fsS https://grip.example.com/healthz
curl -fsS -H "Authorization: Bearer <TOKEN>" https://grip.example.com/v1/tokens/validate
```

UI shell and UI session endpoints over TLS:

```bash
curl -fsSI https://grip.example.com/ui

curl -i -sS -X POST \
  -H "Authorization: Bearer <TOKEN>" \
  https://grip.example.com/ui/api/session/login
```

Create a tunnel with an explicit ULID:

```bash
grip --edge-url https://grip.example.com login --token <TOKEN>
grip --edge-url https://grip.example.com http 3000 --tunnel-id 01khnmrv31bsawtp3k4t0p44dv
```

Expected public forwarding URL pattern:

- `https://01khnmrv31bsawtp3k4t0p44dv.grip.example.com/`

## 7. Rollout and Operations

- Keep `grip-edge` bound to loopback; expose only Caddy publicly.
- Restrict server firewall: allow `22`, `80`, `443`; block public access to `8787`.
- Rotate `GRIP_SEED_TOKEN` and reload service:

```bash
sudo systemctl restart grip-edge
```

- Monitor:
  - `journalctl -u grip-edge -f`
  - `journalctl -u caddy -f`

## Operational Notes

- Current control-plane tunnel state is in-memory. Restarting `grip-edge` clears active tunnels; automate re-registration if required.
- Wildcard certificates usually require DNS challenge automation in Caddy (provider plugin).
- Subdomain routing depends on preserving the original `Host` header from Caddy to `grip-edge`.

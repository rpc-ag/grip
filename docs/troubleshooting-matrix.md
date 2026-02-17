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

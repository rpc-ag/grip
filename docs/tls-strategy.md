# TLS Strategy (Dev and Staging)

This document defines a runnable TLS strategy for MVP environments.

## Scope

- Dev: self-signed TLS for local validation.
- Staging: proxy-terminated TLS with managed certificates.
- MVP note: shared wildcard endpoint flow remains the active endpoint model.

## Option A: Dev self-signed TLS (runnable)

1. Start the base edge service:

```bash
cp .env.sample .env
docker compose up --build -d
```

2. Generate local self-signed cert/key:

```bash
./deploy/tls/generate-self-signed.sh
```

3. Start TLS proxy overlay:

```bash
docker compose -f docker-compose.yml -f deploy/tls/docker-compose.tls.yml up -d
```

4. Verify HTTPS health through TLS proxy:

```bash
curl -k -sS https://127.0.0.1:8443/healthz
openssl s_client -connect 127.0.0.1:8443 -servername localhost
```

The Caddy proxy terminates TLS and forwards to `grip-edge:8787`.

## Option B: Staging proxy-terminated TLS (runnable)

Use the same compose overlay with staging certificate material:

1. Place cert/key files at `deploy/tls/certs/dev-cert.pem` and `deploy/tls/certs/dev-key.pem` (or replace with managed cert/key at these mounted paths).
2. Start base edge and TLS proxy:

```bash
docker compose up --build -d
docker compose -f docker-compose.yml -f deploy/tls/docker-compose.tls.yml up -d
```

3. Validate TLS endpoint and control API path via proxy:

```bash
curl -k -sS https://127.0.0.1:8443/healthz
curl -k -sS -H "Authorization: Bearer dev-token" https://127.0.0.1:8443/v1/tokens/validate
```

## Operational notes

- TLS termination is explicitly handled by proxy in this strategy.
- For local self-signed usage, `curl -k` is expected.
- For staging, replace cert/key with CA-issued material and remove insecure client behavior.
- Stop services with:

```bash
docker compose -f docker-compose.yml -f deploy/tls/docker-compose.tls.yml down
docker compose down
```

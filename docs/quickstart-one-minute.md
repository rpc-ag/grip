# One-Minute Quickstart (MVP)

This quickstart gets a local `grip-edge` instance running and verifies the core
control-plane flow in under a minute.

## Prerequisites

- Clean checkout of this repository; run commands from repository root.
- Docker with Compose support
- `curl`
- Rust toolchain (`cargo`) for CLI status checks

## Steps

1. Prepare environment and start the edge:

```bash
cp .env.sample .env
docker compose up --build -d
```

2. Verify edge health:

```bash
curl -sS http://127.0.0.1:8787/healthz
```

Expected output:

```text
ok
```

3. Validate the seeded token:

```bash
curl -sS \
  -H "Authorization: Bearer dev-token" \
  http://127.0.0.1:8787/v1/tokens/validate
```

4. Create and list a tunnel through control API v1:

```bash
curl -sS \
  -H "Authorization: Bearer dev-token" \
  -H "Idempotency-Key: quickstart-create-1" \
  -H "Content-Type: application/json" \
  -d '{"name":"quickstart","protocol":"http","destination_port":3000}' \
  http://127.0.0.1:8787/v1/tunnels

curl -sS \
  -H "Authorization: Bearer dev-token" \
  http://127.0.0.1:8787/v1/tunnels
```

5. Forward test traffic through the tunnel subdomain:

```bash
curl -sS \
  -H "Host: <tunnel-id>.grip.local" \
  http://127.0.0.1:8787/healthz?source=quickstart
```

With DNS/hosts mapped for `grip.local`, you can call `http://<tunnel-id>.grip.local/...` directly.

6. Use CLI status surfaces:

```bash
cargo run --bin grip -- status
cargo run --bin grip -- status --live
```

7. Stop local environment:

```bash
docker compose down
```

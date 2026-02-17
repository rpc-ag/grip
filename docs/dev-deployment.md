# Dev Deployment Artifacts (MVP)

This project ships a development deployment baseline using Docker and Compose.

## Included artifacts

- `Dockerfile`: builds and packages the `grip-edge` runtime binary.
- `docker-compose.yml`: one-command local startup for the edge service.
- `.env.sample`: environment variable template for local runs.

## Quick start

1. Copy env template:

```bash
cp .env.sample .env
```

2. Build and run:

```bash
docker compose up --build
```

3. Verify health endpoint:

```bash
curl -sS http://127.0.0.1:8787/healthz
```

4. Validate seeded token:

```bash
curl -sS \
  -H "Authorization: Bearer dev-token" \
  http://127.0.0.1:8787/v1/tokens/validate
```

## Environment variables

- `GRIP_EDGE_LISTEN_ADDR`: address bound by `grip-edge` inside the container.
- `GRIP_EDGE_PORT`: host port published by compose.
- `GRIP_SEED_OWNER_ID`: owner id for seeded development token.
- `GRIP_SEED_TOKEN`: development bearer token for control API testing.
- `GRIP_TUNNEL_FORWARD_HOST`: host/IP used by edge to reach local relay agents.
- `GRIP_TUNNEL_BASE_DOMAIN`: base domain for subdomain routing (`<tunnel-id>.grip.local` by default).

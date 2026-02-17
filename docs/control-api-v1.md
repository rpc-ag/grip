# Control API v1 (MVP)

This document defines the MVP control-plane API for tunnel lifecycle and token validation.

## Versioning

All success and error payloads include `api_version: "v1"` as a stable schema field.

## Authentication

Endpoints require `Authorization: Bearer <token>`.

- Missing token returns `401` with error code `CONTROL_TOKEN_MISSING`.
- Invalid token returns `401` with error code `CONTROL_TOKEN_INVALID`.
- Revoked token returns `401` with error code `CONTROL_TOKEN_REVOKED`.
- Expired token returns `401` with error code `CONTROL_TOKEN_EXPIRED`.

Token matching uses a constant-time comparison against stored token hashes.

Mutating endpoints also require `Idempotency-Key: <key>`.

- Missing idempotency key returns `400` with `CONTROL_IDEMPOTENCY_KEY_MISSING`.
- Invalid/blank idempotency key returns `400` with `CONTROL_IDEMPOTENCY_KEY_INVALID`.
- Same idempotency key with different normalized payload returns `409` with `CONTROL_IDEMPOTENCY_PAYLOAD_CONFLICT`.

## Endpoints

### Validate token

- `GET /v1/tokens/validate`
- Returns:
  - `200` `{ "api_version": "v1", "valid": true, "owner_id": "<owner>" }`

### Create tunnel

- `POST /v1/tunnels`
- Required headers:
  - `Authorization: Bearer <token>`
  - `Idempotency-Key: <key>`
- Request body:
  - `name: string`
  - `protocol: "http" | "tcp"`
  - `destination_port: u16`
- Returns:
  - `201` with created tunnel payload
- Validation:
  - empty `name` or invalid port returns `400` with `CONTROL_INVALID_REQUEST`
  - invalid endpoint name returns `400` with `CONTROL_ENDPOINT_NAME_INVALID`
  - endpoint name collision returns `409` with `CONTROL_ENDPOINT_NAME_CONFLICT`
  - payload mismatch for same idempotency key returns `409` with `CONTROL_IDEMPOTENCY_PAYLOAD_CONFLICT`

### List tunnels

- `GET /v1/tunnels`
- Returns only tunnels owned by the authenticated token owner.

### Delete tunnel

- `DELETE /v1/tunnels/:tunnel_id`
- Required headers:
  - `Authorization: Bearer <token>`
  - `Idempotency-Key: <key>`
- Returns:
  - `204` when tunnel is deleted
  - `404` `CONTROL_TUNNEL_NOT_FOUND` when tunnel id does not exist
  - `403` `CONTROL_OWNER_MISMATCH` when token owner does not own the tunnel

## Error envelope

All errors use:

```json
{
  "api_version": "v1",
  "error": {
    "code": "CONTROL_*",
    "message": "human-readable summary",
    "help": "operator remediation text"
  }
}
```

Error codes are stable machine-readable identifiers designed for CLI/API consumers.

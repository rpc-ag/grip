# Control API Lifecycle Contract Tests (MVP)

The lifecycle contract suite validates stable API behavior for the MVP control endpoints.

## Covered endpoints

- `GET /v1/tokens/validate`
- `POST /v1/tunnels`
- `GET /v1/tunnels`
- `DELETE /v1/tunnels/:tunnel_id`

## Contract assertions

- Success payloads include `api_version: "v1"` and stable required fields.
- Error payloads include `api_version` and `error.{code,message,help}`.
- Lifecycle responses retain expected status codes (`201`, `200`, `204`, `403`, `404`, `401`).

## Verification command

```bash
cargo test --test control_api_contract
```

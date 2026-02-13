# Endpoint Policy (MVP)

This policy defines endpoint naming, collision behavior, and ownership handling for tunnel creation/deletion.

## Naming rules

- Endpoint names are canonicalized to lowercase.
- Allowed characters: `a-z`, `0-9`, `-`.
- Empty names and names with unsupported characters are rejected.

## Collision behavior

- Endpoint name collisions are deterministic.
- If a canonical endpoint name already exists, create is rejected with:
  - HTTP status `409`
  - error code `CONTROL_ENDPOINT_NAME_CONFLICT`

## Ownership handling

- Ownership mismatches are hard deny.
- Ownership mismatches are audited for:
  - create attempts that collide with an endpoint owned by another owner
  - delete attempts against another owner's tunnel

Audit events capture:

- action (`create` or `delete`)
- actor owner id
- resource owner id
- endpoint name
- reason (`ownership_mismatch`)

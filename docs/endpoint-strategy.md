# Endpoint Strategy (MVP + Post-MVP Path)

This document defines endpoint strategy for Phase 00 and the planned custom-domain path immediately after MVP.

## MVP default endpoint strategy

MVP uses a shared wildcard domain flow only.

- Custom domains are out of scope for MVP.
- Public endpoints are allocated from the shared wildcard namespace.
- Endpoint naming/collision/ownership behavior follows `docs/endpoint-policy.md`.

Example shape:

- `https://<endpoint>.<shared-wildcard-domain>`

Operational expectations in MVP:

- Endpoint creation is deterministic and ownership-checked.
- Route resolution follows deterministic precedence from `docs/ingress-route-resolution.md`.
- If the backing tunnel is offline, ingress returns the stable unavailable contract.

## Custom domain path (immediate post-MVP)

Custom domains move to the immediate post-MVP milestone (Phase 02 beta).

Planned progression:

1. Add domain binding APIs and ownership validation for custom hostnames.
2. Support DNS verification workflow for customer-managed domains.
3. Add TLS/SNI validation for bound custom hosts.
4. Promote from beta to default-ready only after Phase 02 stability gates pass.

Until Phase 02 beta ships, operators should use the shared wildcard endpoint flow in production deployments.

## Compatibility statement

This strategy preserves MVP delivery speed while keeping a clear migration path:

- MVP: wildcard/shared domain only (default and required).
- Post-MVP (Phase 02 beta): custom domain onboarding begins.

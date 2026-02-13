# Ingress Route Resolution (MVP)

This document defines the Phase 00 ingress routing behavior for HTTP and TCP tunnels.

## Deterministic HTTP precedence

HTTP route resolution order is fixed:

1. Exact host + matching path prefix
2. Wildcard host + matching path prefix
3. Default HTTP route

Within the same host class, the most specific (longest) matching path prefix wins.

## Deterministic TCP resolution

TCP routes resolve by exact external port match only.

- Found: route to the configured tunnel target.
- Not found: return no route match.

## Offline tunnel behavior

If a matched tunnel is offline, ingress returns a stable unavailable response:

- HTTP status: `503 Service Unavailable`
- Error code: `INGRESS_TUNNEL_OFFLINE`
- Remediation text: `Reconnect the agent backing this tunnel, then retry the request.`

Error payload shape:

```json
{
  "api_version": "v1",
  "error": {
    "code": "INGRESS_TUNNEL_OFFLINE",
    "message": "tunnel `<id>` is offline: <reason>",
    "help": "Reconnect the agent backing this tunnel, then retry the request."
  }
}
```

This response contract is intentionally machine-readable and stable for CLI/operator tooling.

# Status Dashboard Modes (MVP)

`grip status` supports two output modes:

- Default (non-interactive): machine-readable plain text.
- Live mode (`--live`): `ratatui` dashboard view.

## Default plain output

Default mode is script-friendly and includes stable fields:

- `mode=plain`
- `requests_per_sec_current=<value>`
- `tunnel_p99_latency_ms=<value>`
- `recent_requests=<serialized-list>`

## Live dashboard (`--live`)

Live mode renders a `ratatui` dashboard with mandatory widgets:

- requests/sec sparkline
- last 5 requests
- tunnel p99 latency

This keeps operator-focused visual status available while preserving machine-readable defaults.

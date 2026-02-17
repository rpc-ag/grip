# Phase 02 Transport Engineering Core Closure

This closure completes the Phase 02 transport engineering core batch:

- `91` QUIC transport adapter with operational connect/send/receive path and profile-driven
  flow-control config
- `92` WS fallback transport adapter with QUIC-parity behavior and profile-driven flow-control
  config
- `93` shared transport conformance harness for protocol-semantic parity
- `94` deterministic trace parity layer for canonical command-log/golden-trace comparison
- `95` reconnect state machine policies (jittered exponential backoff, cap, terminal handling)

## Implementation contract

- Transport profile settings now include both:
  - buffer pool sizing
  - flow-control budgets (`max_streams`, `send_window_bytes`, `recv_window_bytes`)
- QUIC and WS `with_transport_profile(...)` apply profile flow-control settings directly.
- Canonical parity cases are centralized in shared conformance code:
  - `single_frame`
  - `reused_stream`
  - `multi_stream`
- Reconnect policy keeps deterministic jittered exponential backoff with cap and terminal
  `NeedsAttention` state after max attempts.

## Verification suite

- `quic_adapter_integration`
- `ws_adapter_integration`
- `transport_profile_config`
- `transport_profile_config_doc`
- `transport_adapter_conformance_compile`
- `transport_adapter_parity_conformance`
- `phase02_transport_golden_trace_doc`
- `reconnect_storm_smoke`
- `reconnect_storm_multi_client`
- `reconnect_storm_multi_client_doc`
- `transport_handshake_auth_timeouts`
- `reconnect::tests` (lib)

## Runner

- `scripts/phase02-transport-engineering-core-check.sh`

```bash
bash scripts/phase02-transport-engineering-core-check.sh
```

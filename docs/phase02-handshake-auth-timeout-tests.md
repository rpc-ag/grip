# Phase 02 Handshake/Auth Timeout Integration Tests

This document closes the remaining Phase 02 transport timeout test task by validating deterministic
timeout handling for both transport adapters:

- QUIC adapter
- WS adapter

## Timeout contract

- Handshake timeout path:
  - authority prefix `__grip_test_handshake_timeout__`
  - returns `TransportAdapterError::HandshakeTimeout { timeout_ms: 1500 }`
- Auth timeout path:
  - authority prefix `__grip_test_auth_timeout__`
  - returns `TransportAdapterError::AuthTimeout { timeout_ms: 1000 }`
- After a timeout error:
  - no pending event is queued
  - adapter remains disconnected (`send` returns `NotConnected`)
  - next valid `connect` succeeds and emits `Connected`

## Verification

- `tests/transport_handshake_auth_timeouts.rs`
  - `quic_and_ws_handshake_timeout_is_reported_and_recoverable`
  - `quic_and_ws_auth_timeout_is_reported_and_recoverable`

## Runner

- `scripts/phase02-handshake-auth-timeout-check.sh`

```bash
bash scripts/phase02-handshake-auth-timeout-check.sh
```

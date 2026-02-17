# Transport Adapter Parity Contract (Phase 02)

This document defines the canonical behavior contract that both transport adapters must satisfy:

- `QuicTransportAdapter`
- `WsTransportAdapter`

Both implementations must be behaviorally identical through the shared `TransportAdapter` contract.

## Scope

- Shared surface:
  - `connect(target)`
  - `send(frame)`
  - `recv()`
  - `close(reason)`
- Shared target fixture in conformance runs:
  - `127.0.0.1:443`

## Canonical parity invariants

1. Connect invariant
  - First observed event after a successful `connect` is:
    - `TransportEvent::Connected { authority: "127.0.0.1:443" }`

2. Frame echo invariant
  - `send(TransportFrame { stream_id, payload })` is followed by matching
    `TransportEvent::Frame` with the same `stream_id` and payload bytes.

3. Graceful close invariant
  - `close(CloseReason::Graceful)` is followed by:
    - `TransportEvent::Closed(CloseReason::Graceful)`

4. Canonical trace invariants
  - `single_frame`
  - `reused_stream`
  - `multi_stream`
  - For each case, QUIC and WS traces must both equal the canonical expected trace and must equal each other.

5. Empty-queue error parity invariant
  - Calling `recv()` with no pending event yields:
    - `TransportAdapterError::NoPendingEvent`
  - Error class must match across QUIC and WS.

## Expected adapter behavior matrix

| Operation | Required outcome |
| --- | --- |
| `connect` | Emits one `Connected` event with canonical authority. |
| `send` | Accepts frame when connected and within flow-control limits. |
| `recv` | Returns queued canonical events in deterministic order. |
| `close(Graceful)` | Emits one `Closed(Graceful)` event. |
| `recv` with empty queue | Returns `TransportAdapterError::NoPendingEvent`. |

## Conformance references

- `tests/transport_adapter_parity_conformance.rs`
  - `conformance_suite_produces_identical_canonical_traces_for_quic_and_ws`
- `tests/transport_adapter_conformance_compile.rs`
  - `conformance_harness_produces_parity_trace_for_quic_and_ws`
  - `adapters_expose_consistent_error_for_recv_without_events`
- `docs/transport-golden-trace-conformance.md`
  - golden-trace normalization method and accepted diff policy for canonical traces

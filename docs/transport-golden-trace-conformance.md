# Transport Golden-Trace Conformance (Phase 02)

This document defines the deterministic golden-trace method used to prove QUIC/WS semantic
parity for canonical control-plane scenarios.

## Canonical trace cases

The conformance suite runs these canonical command-log cases against both adapters:

- `single_frame`
- `reused_stream`
- `multi_stream`

Each case captures a full event trace from `connect` through graceful `close`.

## Conformance method

1. Run the same case against `TransportAdapterKind::Quic` and `TransportAdapterKind::WebSocket`.
2. Capture event traces in deterministic order.
3. Compare each adapter trace to the canonical expected trace fixture.
4. Compare QUIC and WS traces directly (`trace_quic == trace_ws`).
5. Fail immediately on any mismatch.

Primary test:

- `conformance_suite_produces_identical_canonical_traces_for_quic_and_ws`

## Canonical normalization contract

Trace comparison is normalization-free at runtime because the event model is already canonical:

- fixed event ordering by API sequence
- stable `TransportEvent` variants
- exact `stream_id` and payload-byte equality checks
- explicit close reason equality (`CloseReason::Graceful`)

## Accepted diff policy

Accepted diff policy is strict for canonical traces:

- No differences are accepted in event sequence, event kind, `stream_id`, payload bytes, or
  close reason.
- Any semantic difference between QUIC and WS traces is release-blocking for Phase 02.

Non-semantic metadata (for example external test harness logs) is out of scope for this parity
comparison and must not influence trace-equality decisions.

## Verification

Suggested command:

```bash
cargo test --test transport_adapter_parity_conformance --test transport_adapter_conformance_compile -- --test-threads=1
```

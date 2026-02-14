# Protocol/State Invariants Proptest (Phase 03)

Phase 03 adds property-based tests for protocol and state invariants using `proptest`.

## Covered invariants

- Protocol decode roundtrip preserves schema version, stream id, and payload bytes.
- Payload/header length mismatch is always classed as `DecodeErrorClass::Malformed`.
- Unsupported schema versions are always classed as `DecodeErrorClass::UnsupportedVersion`.
- Connection FSM keeps `Closed` terminal: once reached, all future events are rejected.

## Deterministic CI command (fixed seed)

```bash
PROPTEST_RNG_ALGORITHM=cc PROPTEST_RNG_SEED=20260214 PROPTEST_CASES=256 \
  cargo test --test protocol_state_invariants_proptest --test protocol_state_invariants_proptest_doc -- --test-threads=1
```

## Nightly randomized coverage command

```bash
env -u PROPTEST_RNG_SEED \
  PROPTEST_RNG_ALGORITHM=cc PROPTEST_CASES=2048 \
  cargo test --test protocol_state_invariants_proptest -- --test-threads=1
```

Notes:
- CI keeps a fixed seed for reproducible failures.
- Nightly drops the fixed seed to exercise randomized input exploration.

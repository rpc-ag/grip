# Tracing Boundary Spans (Phase 03)

Phase 03 requires trace span coverage across critical boundaries:

- transport
- decode
- persistence
- replay

## Instrumented boundaries

- `src/transport/quic.rs` and `src/transport/ws.rs`
  - span name: `transport_boundary`
  - required fields: `boundary`, `component`, `operation`, `parent_id`
- `src/introspection/decode.rs`
  - span name: `decode_boundary`
  - required fields: `boundary`, `component`, `operation`, `parent_id`
- `src/persistence/mod.rs`
  - span names: `persistence_boundary`, `replay_boundary`
  - required fields: `boundary`, `component`, `operation`, `parent_id`

## Verification

- Integration test: `tests/tracing_boundary_spans.rs`
- The test asserts:
  - all four boundaries are present
  - required span fields are non-empty on captured spans

Suggested command:

```bash
cargo test --test tracing_boundary_spans --test tracing_boundary_spans_doc -- --test-threads=1
```


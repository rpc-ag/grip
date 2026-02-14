# Introspection Failure Isolation (Phase 03)

Phase 03 requires introspection failures to be non-fatal to core transport flow.

## Integration test coverage

- `tests/introspection_failure_isolation.rs`
- Test: `introspection_failure_isolation_keeps_data_plane_flow_running`

## Contract verified

- Introspection decode failure is induced with malformed metadata/payload length mismatch.
- Failure is signaled via classed decode error metric:
  - `grip_decode_error_malformed_total`
- After the decode failure signal, data-plane operations still complete:
  - transport connect event
  - transport send/recv frame flow
  - graceful close event
- Coverage runs against both adapters:
  - `TransportAdapterKind::Quic`
  - `TransportAdapterKind::WebSocket`

Suggested command:

```bash
cargo test --test introspection_failure_isolation --test introspection_failure_isolation_doc -- --test-threads=1
```

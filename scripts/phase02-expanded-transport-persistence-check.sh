#!/usr/bin/env bash
set -euo pipefail

PHASE02_EXPANDED_ARTIFACT_DIR="${PHASE02_EXPANDED_ARTIFACT_DIR:-ci-artifacts/phase02-expanded}"
PHASE02_EXPANDED_REPORT_PATH="${PHASE02_EXPANDED_REPORT_PATH:-${PHASE02_EXPANDED_ARTIFACT_DIR}/phase02-expanded-acceptance-report.md}"
PHASE02_EXPANDED_TEST_LOG_PATH="${PHASE02_EXPANDED_ARTIFACT_DIR}/phase02-expanded-acceptance-tests.log"

mkdir -p "${PHASE02_EXPANDED_ARTIFACT_DIR}"

cargo test \
  --test quic_adapter_integration \
  --test ws_adapter_integration \
  --test transport_adapter_conformance_compile \
  --test transport_adapter_parity_conformance \
  --test persistence_write_actor \
  --test replay_chunk_streaming \
  --test replay_memory_bounds \
  --test buffer_reuse_soak \
  --test phase02_expanded_transport_persistence_doc \
  --test phase02_expanded_transport_persistence_runner \
  -- --test-threads=1 \
  >"${PHASE02_EXPANDED_TEST_LOG_PATH}" 2>&1

cat <<'EOF' >"${PHASE02_EXPANDED_REPORT_PATH}"
# Phase 02 Expanded Transport + Persistence Acceptance Report

- Result: PASS
- Scope:
  - handshake/read-write/close semantic parity across QUIC and WS
  - persistence queue capacity and deterministic overflow behavior
  - replay chunk/window/cancellation/timeout behavior
  - pooled transport buffer lease behavior on hot paths

## Verification

```bash
cargo test --test quic_adapter_integration --test ws_adapter_integration --test transport_adapter_conformance_compile --test transport_adapter_parity_conformance --test persistence_write_actor --test replay_chunk_streaming --test replay_memory_bounds --test buffer_reuse_soak --test phase02_expanded_transport_persistence_doc --test phase02_expanded_transport_persistence_runner -- --test-threads=1
```
EOF

cat "${PHASE02_EXPANDED_REPORT_PATH}"

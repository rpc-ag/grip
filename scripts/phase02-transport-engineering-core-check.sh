#!/usr/bin/env bash
set -euo pipefail

ARTIFACT_DIR="${ARTIFACT_DIR:-ci-artifacts/phase02-transport-engineering-core}"
REPORT_PATH="${REPORT_PATH:-${ARTIFACT_DIR}/phase02-transport-engineering-core-report.md}"
TEST_LOG_PATH="${ARTIFACT_DIR}/phase02-transport-engineering-core-tests.log"

mkdir -p "${ARTIFACT_DIR}"

{
  cargo test \
    --test quic_adapter_integration \
    --test ws_adapter_integration \
    --test transport_profile_config \
    --test transport_profile_config_doc \
    --test transport_adapter_conformance_compile \
    --test transport_adapter_parity_conformance \
    --test phase02_transport_golden_trace_doc \
    --test reconnect_storm_smoke \
    --test reconnect_storm_multi_client \
    --test reconnect_storm_multi_client_doc \
    --test transport_handshake_auth_timeouts \
    --test phase02_transport_engineering_core_doc \
    --test phase02_transport_engineering_core_runner \
    -- --test-threads=1

  cargo test reconnect::tests --lib -- --test-threads=1
} >"${TEST_LOG_PATH}" 2>&1

cat <<'EOF_REPORT' >"${REPORT_PATH}"
# Phase 02 Transport Engineering Core Closure Report

- Result: PASS
- Scope:
  - QUIC/WS operational adapter paths with profile-driven flow-control config
  - shared conformance/parity harness and deterministic golden-trace cases
  - reconnect policy jitter/backoff/cap/terminal behavior

## Verification

```bash
cargo test --test quic_adapter_integration --test ws_adapter_integration --test transport_profile_config --test transport_profile_config_doc --test transport_adapter_conformance_compile --test transport_adapter_parity_conformance --test phase02_transport_golden_trace_doc --test reconnect_storm_smoke --test reconnect_storm_multi_client --test reconnect_storm_multi_client_doc --test transport_handshake_auth_timeouts --test phase02_transport_engineering_core_doc --test phase02_transport_engineering_core_runner -- --test-threads=1
cargo test reconnect::tests --lib -- --test-threads=1
```
EOF_REPORT

cat "${REPORT_PATH}"

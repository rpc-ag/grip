#!/usr/bin/env bash
set -euo pipefail

ARTIFACT_DIR="${ARTIFACT_DIR:-ci-artifacts/phase02-handshake-auth-timeouts}"
REPORT_PATH="${REPORT_PATH:-${ARTIFACT_DIR}/phase02-handshake-auth-timeouts-report.md}"
TEST_LOG_PATH="${ARTIFACT_DIR}/phase02-handshake-auth-timeouts-tests.log"

mkdir -p "${ARTIFACT_DIR}"

cargo test \
  --test transport_handshake_auth_timeouts \
  --test quic_adapter_integration \
  --test ws_adapter_integration \
  --test phase02_handshake_auth_timeout_doc \
  --test phase02_handshake_auth_timeout_runner \
  -- --test-threads=1 \
  >"${TEST_LOG_PATH}" 2>&1

cat <<'EOF_REPORT' >"${REPORT_PATH}"
# Phase 02 Handshake/Auth Timeout Integration Report

- Result: PASS
- Scope:
  - QUIC and WS handshake timeout behavior
  - QUIC and WS auth timeout behavior
  - recovery after timeout without stale queued events

## Verification

```bash
cargo test --test transport_handshake_auth_timeouts --test quic_adapter_integration --test ws_adapter_integration --test phase02_handshake_auth_timeout_doc --test phase02_handshake_auth_timeout_runner -- --test-threads=1
```
EOF_REPORT

cat "${REPORT_PATH}"

#!/usr/bin/env bash
set -euo pipefail

ARTIFACT_DIR="${ARTIFACT_DIR:-ci-artifacts/phase04-control-plane-api-contract}"
REPORT_PATH="${REPORT_PATH:-${ARTIFACT_DIR}/phase04-control-plane-api-contract-report.md}"
TEST_LOG_PATH="${ARTIFACT_DIR}/phase04-control-plane-api-contract-tests.log"
RUN_DATE="$(date -u +%Y-%m-%d)"

mkdir -p "${ARTIFACT_DIR}"

cargo test \
  --test control_api \
  --test control_api_contract \
  --test phase04_control_plane_idempotency \
  --test phase04_control_plane_idempotency_doc \
  --test error_taxonomy \
  --test error_taxonomy_doc \
  --test phase04_control_plane_api_contract_closure_doc \
  --test phase04_control_plane_api_contract_closure_runner \
  -- --test-threads=1 \
  >"${TEST_LOG_PATH}" 2>&1

cat >"${REPORT_PATH}" <<EOF
# Phase 04 Control-Plane API Contract Closure Report

- Date (UTC): \`${RUN_DATE}\`
- Status: PASS
- DoD item 25 (structured operator-facing error codes + remediation): PASS
- DoD item 28 (idempotency-key enforcement + dedup policy for mutating APIs): PASS
- Verification command:
  - \`cargo test --test control_api --test control_api_contract --test phase04_control_plane_idempotency --test phase04_control_plane_idempotency_doc --test error_taxonomy --test error_taxonomy_doc --test phase04_control_plane_api_contract_closure_doc --test phase04_control_plane_api_contract_closure_runner -- --test-threads=1\`
- Test log: \`${TEST_LOG_PATH}\`
EOF

cat "${REPORT_PATH}"

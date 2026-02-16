#!/usr/bin/env bash
set -euo pipefail

ARTIFACT_DIR="${ARTIFACT_DIR:-ci-artifacts/phase04-live-status}"
DASHBOARD_PATH="${DASHBOARD_PATH:-${ARTIFACT_DIR}/phase04-live-status-dashboard.txt}"
TEST_LOG_PATH="${ARTIFACT_DIR}/phase04-live-status-tests.log"

mkdir -p "${ARTIFACT_DIR}"

PHASE04_LIVE_STATUS_DASHBOARD_PATH="${DASHBOARD_PATH}" \
cargo test \
  --test phase04_live_operator_status_ux \
  --test phase04_live_operator_status_ux_runner \
  --test phase04_live_operator_status_ux_doc \
  -- --test-threads=1 \
  >"${TEST_LOG_PATH}" 2>&1

if [[ ! -f "${DASHBOARD_PATH}" ]]; then
  echo "expected live status dashboard artifact at ${DASHBOARD_PATH}" >&2
  exit 1
fi

cat "${DASHBOARD_PATH}"

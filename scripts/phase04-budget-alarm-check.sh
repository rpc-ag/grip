#!/usr/bin/env bash
set -euo pipefail

ARTIFACT_DIR="${ARTIFACT_DIR:-ci-artifacts/phase04-budget-alarms}"
REPORT_PATH="${REPORT_PATH:-${ARTIFACT_DIR}/phase04-budget-alarms-report.md}"
TEST_LOG_PATH="${ARTIFACT_DIR}/phase04-budget-alarms-tests.log"

mkdir -p "${ARTIFACT_DIR}"

PHASE04_BUDGET_REPORT_PATH="${REPORT_PATH}" \
cargo test \
  --test phase04_budget_alarm_governance \
  --test phase04_budget_alarm_runner \
  --test phase04_budget_alarm_doc \
  -- --test-threads=1 \
  >"${TEST_LOG_PATH}" 2>&1

if [[ ! -f "${REPORT_PATH}" ]]; then
  echo "expected budget alarm report at ${REPORT_PATH}" >&2
  exit 1
fi

cat "${REPORT_PATH}"

#!/usr/bin/env bash
set -euo pipefail

ARTIFACT_DIR="${ARTIFACT_DIR:-ci-artifacts/phase03-introspection-budget}"
REPORT_PATH="${REPORT_PATH:-${ARTIFACT_DIR}/phase03-introspection-budget-report.md}"
TEST_LOG_PATH="${ARTIFACT_DIR}/phase03-introspection-budget-tests.log"

mkdir -p "${ARTIFACT_DIR}"

PHASE03_INTROSPECTION_BUDGET_REPORT_PATH="${REPORT_PATH}" \
cargo test \
  --test introspection_execution_guards \
  --test introspection_execution_guards_doc \
  --test phase03_introspection_budget_guards \
  --test phase03_introspection_budget_guards_doc \
  --test phase03_introspection_budget_guards_runner \
  -- --test-threads=1 \
  >"${TEST_LOG_PATH}" 2>&1

if [[ ! -f "${REPORT_PATH}" ]]; then
  echo "expected introspection budget report at ${REPORT_PATH}" >&2
  exit 1
fi

cat "${REPORT_PATH}"

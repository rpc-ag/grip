#!/usr/bin/env bash
set -euo pipefail

ARTIFACT_DIR="${ARTIFACT_DIR:-ci-artifacts/phase03-release-gate-block-drill}"
mkdir -p "${ARTIFACT_DIR}"

set +e
PHASE03_BUDGET_SCALE=1 PHASE03_BUDGET_HARD_LIMIT_MIB=1 \
  PHASE03_BUDGET_REPORT_PATH="${ARTIFACT_DIR}/phase03-budget-gate-report.md" \
  scripts/phase03-budget-gate-load.sh \
  >"${ARTIFACT_DIR}/blocked-run.log" 2>&1
EXIT_CODE=$?
set -e

if [[ "${EXIT_CODE}" -eq 0 ]]; then
  echo "expected budget gate failure, but command succeeded" >&2
  exit 1
fi

echo "release gate would block deployment because budget check failed (exit=${EXIT_CODE})"

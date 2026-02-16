#!/usr/bin/env bash
set -euo pipefail

ARTIFACT_DIR="${ARTIFACT_DIR:-ci-artifacts/phase04-slo-gate-block-drill}"
mkdir -p "${ARTIFACT_DIR}"

set +e
PHASE04_SLO_SCALE=1 \
PHASE04_LATENCY_P99_MAX_MS=10 \
PHASE04_ERROR_RATE_MAX_BPS=10 \
PHASE04_SATURATION_MAX_BPS=1000 \
PHASE04_COST_MAX_CENTS_PER_MILLION=50 \
PHASE04_SLO_REPORT_PATH="${ARTIFACT_DIR}/phase04-slo-gate-report.md" \
  bash scripts/phase04-slo-gate-check.sh \
  >"${ARTIFACT_DIR}/blocked-run.log" 2>&1
EXIT_CODE=$?
set -e

if [[ "${EXIT_CODE}" -eq 0 ]]; then
  echo "expected SLO gate failure, but command succeeded" >&2
  exit 1
fi

echo "release gate would block deployment because SLO gate failed (exit=${EXIT_CODE})"

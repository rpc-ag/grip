#!/usr/bin/env bash
set -euo pipefail

ARTIFACT_DIR="${ARTIFACT_DIR:-ci-artifacts/phase04-adversarial-gates}"
REPORT_PATH="${REPORT_PATH:-${ARTIFACT_DIR}/phase04-prolonged-adversarial-gates-report.md}"
TEST_LOG_PATH="${ARTIFACT_DIR}/phase04-prolonged-adversarial-gates-tests.log"

mkdir -p "${ARTIFACT_DIR}"

PHASE04_PROLONGED_ADVERSARIAL_REPORT_PATH="${REPORT_PATH}" \
cargo test \
  --test phase04_chaos_suite \
  --test phase04_chaos_suite_doc \
  --test phase04_chaos_suite_runner \
  --test phase04_prolonged_adversarial_gates \
  --test phase04_prolonged_adversarial_gates_doc \
  --test phase04_prolonged_adversarial_gates_runner \
  -- --test-threads=1 \
  >"${TEST_LOG_PATH}" 2>&1

if [[ ! -f "${REPORT_PATH}" ]]; then
  echo "expected prolonged adversarial gate report at ${REPORT_PATH}" >&2
  exit 1
fi

cat "${REPORT_PATH}"

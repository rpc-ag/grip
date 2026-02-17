#!/usr/bin/env bash
set -euo pipefail

ARTIFACT_DIR="${ARTIFACT_DIR:-ci-artifacts/phase04-extension-certification}"
REPORT_PATH="${REPORT_PATH:-${ARTIFACT_DIR}/phase04-extension-certification-report.json}"
SUMMARY_PATH="${SUMMARY_PATH:-${ARTIFACT_DIR}/phase04-extension-certification-summary.md}"
TEST_LOG_PATH="${ARTIFACT_DIR}/phase04-extension-certification-tests.log"

mkdir -p "${ARTIFACT_DIR}"

PHASE04_EXTENSION_CERT_REPORT_PATH="${REPORT_PATH}" \
PHASE04_EXTENSION_CERT_SUMMARY_PATH="${SUMMARY_PATH}" \
cargo test \
  --test phase04_extension_certification_checklist \
  --test phase04_extension_certification_checklist_runner \
  --test phase04_extension_certification_checklist_doc \
  -- --test-threads=1 \
  >"${TEST_LOG_PATH}" 2>&1

if [[ ! -f "${REPORT_PATH}" ]]; then
  echo "expected extension certification report at ${REPORT_PATH}" >&2
  exit 1
fi

if [[ ! -f "${SUMMARY_PATH}" ]]; then
  echo "expected extension certification summary at ${SUMMARY_PATH}" >&2
  exit 1
fi

cat "${SUMMARY_PATH}"

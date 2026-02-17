#!/usr/bin/env bash
set -euo pipefail

ARTIFACT_DIR="${ARTIFACT_DIR:-ci-artifacts/phase04-extension-process}"
CONTRACT_PATH="${CONTRACT_PATH:-${ARTIFACT_DIR}/phase04-extension-process-contract.json}"
SUMMARY_PATH="${SUMMARY_PATH:-${ARTIFACT_DIR}/phase04-extension-process-summary.md}"
TEST_LOG_PATH="${ARTIFACT_DIR}/phase04-extension-process-tests.log"

mkdir -p "${ARTIFACT_DIR}"

PHASE04_EXTENSION_PROCESS_CONTRACT_PATH="${CONTRACT_PATH}" \
PHASE04_EXTENSION_PROCESS_SUMMARY_PATH="${SUMMARY_PATH}" \
cargo test \
  --test phase04_extension_process_boundary \
  --test phase04_extension_process_boundary_runner \
  --test phase04_extension_process_boundary_doc \
  -- --test-threads=1 \
  >"${TEST_LOG_PATH}" 2>&1

if [[ ! -f "${CONTRACT_PATH}" ]]; then
  echo "expected extension process contract at ${CONTRACT_PATH}" >&2
  exit 1
fi

if [[ ! -f "${SUMMARY_PATH}" ]]; then
  echo "expected extension process summary at ${SUMMARY_PATH}" >&2
  exit 1
fi

cat "${SUMMARY_PATH}"

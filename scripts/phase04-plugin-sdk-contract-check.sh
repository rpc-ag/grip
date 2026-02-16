#!/usr/bin/env bash
set -euo pipefail

ARTIFACT_DIR="${ARTIFACT_DIR:-ci-artifacts/phase04-plugin-sdk}"
CONTRACT_PATH="${CONTRACT_PATH:-${ARTIFACT_DIR}/phase04-plugin-sdk-contract.json}"
SUMMARY_PATH="${SUMMARY_PATH:-${ARTIFACT_DIR}/phase04-plugin-sdk-summary.md}"
TEST_LOG_PATH="${ARTIFACT_DIR}/phase04-plugin-sdk-tests.log"

mkdir -p "${ARTIFACT_DIR}"

PHASE04_PLUGIN_SDK_CONTRACT_PATH="${CONTRACT_PATH}" \
PHASE04_PLUGIN_SDK_SUMMARY_PATH="${SUMMARY_PATH}" \
cargo test \
  --test phase04_plugin_sdk_contract \
  --test phase04_plugin_sdk_contract_runner \
  --test phase04_plugin_sdk_contract_doc \
  -- --test-threads=1 \
  >"${TEST_LOG_PATH}" 2>&1

if [[ ! -f "${CONTRACT_PATH}" ]]; then
  echo "expected plugin sdk contract artifact at ${CONTRACT_PATH}" >&2
  exit 1
fi

if [[ ! -f "${SUMMARY_PATH}" ]]; then
  echo "expected plugin sdk summary artifact at ${SUMMARY_PATH}" >&2
  exit 1
fi

cat "${SUMMARY_PATH}"

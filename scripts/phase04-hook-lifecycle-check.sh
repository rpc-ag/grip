#!/usr/bin/env bash
set -euo pipefail

ARTIFACT_DIR="${ARTIFACT_DIR:-ci-artifacts/phase04-hook-lifecycle}"
SPEC_PATH="${SPEC_PATH:-${ARTIFACT_DIR}/phase04-hook-lifecycle-spec.json}"
SUMMARY_PATH="${SUMMARY_PATH:-${ARTIFACT_DIR}/phase04-hook-lifecycle-summary.md}"
TEST_LOG_PATH="${ARTIFACT_DIR}/phase04-hook-lifecycle-tests.log"

mkdir -p "${ARTIFACT_DIR}"

PHASE04_HOOK_LIFECYCLE_SPEC_PATH="${SPEC_PATH}" \
PHASE04_HOOK_LIFECYCLE_SUMMARY_PATH="${SUMMARY_PATH}" \
cargo test \
  --test phase04_hook_lifecycle \
  --test phase04_hook_lifecycle_runner \
  --test phase04_hook_lifecycle_doc \
  -- --test-threads=1 \
  >"${TEST_LOG_PATH}" 2>&1

if [[ ! -f "${SPEC_PATH}" ]]; then
  echo "expected hook lifecycle spec at ${SPEC_PATH}" >&2
  exit 1
fi

if [[ ! -f "${SUMMARY_PATH}" ]]; then
  echo "expected hook lifecycle summary at ${SUMMARY_PATH}" >&2
  exit 1
fi

cat "${SUMMARY_PATH}"

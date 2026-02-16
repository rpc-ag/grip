#!/usr/bin/env bash
set -euo pipefail

ARTIFACT_DIR="${ARTIFACT_DIR:-ci-artifacts/phase04-observability}"
REPORT_PATH="${REPORT_PATH:-${ARTIFACT_DIR}/phase04-observability-profile-split.md}"
TEST_LOG_PATH="${ARTIFACT_DIR}/phase04-observability-profile-split-tests.log"

mkdir -p "${ARTIFACT_DIR}"

PHASE04_OBSERVABILITY_PROFILE_REPORT_PATH="${REPORT_PATH}" \
cargo test \
  --test phase04_observability_profile_split \
  --test phase04_observability_profile_split_runner \
  --test phase04_observability_profile_split_doc \
  -- --test-threads=1 \
  >"${TEST_LOG_PATH}" 2>&1

if [[ ! -f "${REPORT_PATH}" ]]; then
  echo "expected observability profile split report at ${REPORT_PATH}" >&2
  exit 1
fi

cat "${REPORT_PATH}"

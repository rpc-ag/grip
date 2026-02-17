#!/usr/bin/env bash
set -euo pipefail

ARTIFACT_DIR="${ARTIFACT_DIR:-ci-artifacts/phase04-compatibility-report}"
REPORT_PATH="${REPORT_PATH:-${ARTIFACT_DIR}/phase04-platform-compatibility-report.md}"
TEST_LOG_PATH="${ARTIFACT_DIR}/phase04-platform-compatibility-tests.log"

mkdir -p "${ARTIFACT_DIR}"

PHASE04_COMPATIBILITY_REPORT_PATH="${REPORT_PATH}" \
cargo test \
  --test phase04_compatibility_profile \
  --test phase04_compatibility_profile_doc \
  --test phase04_migration_assistant \
  --test phase04_migration_assistant_doc \
  --test phase04_migration_cookbook_examples \
  --test phase04_migration_cookbook_examples_doc \
  --test phase04_platform_compatibility_report \
  --test phase04_platform_compatibility_report_doc \
  --test phase04_platform_compatibility_report_runner \
  -- --test-threads=1 \
  >"${TEST_LOG_PATH}" 2>&1

if [[ ! -f "${REPORT_PATH}" ]]; then
  echo "expected platform compatibility report at ${REPORT_PATH}" >&2
  exit 1
fi

cat "${REPORT_PATH}"

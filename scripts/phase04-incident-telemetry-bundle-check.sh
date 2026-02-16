#!/usr/bin/env bash
set -euo pipefail

ARTIFACT_DIR="${ARTIFACT_DIR:-ci-artifacts/phase04-incident-telemetry}"
PHASE04_INCIDENT_BUNDLE_PATH="${PHASE04_INCIDENT_BUNDLE_PATH:-${ARTIFACT_DIR}/phase04-incident-telemetry-bundle.json}"
PHASE04_INCIDENT_SUMMARY_PATH="${PHASE04_INCIDENT_SUMMARY_PATH:-${ARTIFACT_DIR}/phase04-incident-telemetry-summary.md}"
TEST_LOG_PATH="${ARTIFACT_DIR}/phase04-incident-telemetry-tests.log"

mkdir -p "${ARTIFACT_DIR}"

PHASE04_INCIDENT_BUNDLE_PATH="${PHASE04_INCIDENT_BUNDLE_PATH}" \
PHASE04_INCIDENT_SUMMARY_PATH="${PHASE04_INCIDENT_SUMMARY_PATH}" \
cargo test \
  --test phase04_incident_telemetry_bundle \
  --test phase04_incident_telemetry_bundle_runner \
  --test phase04_incident_telemetry_bundle_doc \
  -- --test-threads=1 \
  >"${TEST_LOG_PATH}" 2>&1

if [[ ! -f "${PHASE04_INCIDENT_BUNDLE_PATH}" ]]; then
  echo "expected incident bundle at ${PHASE04_INCIDENT_BUNDLE_PATH}" >&2
  exit 1
fi

if [[ ! -f "${PHASE04_INCIDENT_SUMMARY_PATH}" ]]; then
  echo "expected incident summary at ${PHASE04_INCIDENT_SUMMARY_PATH}" >&2
  exit 1
fi

cat "${PHASE04_INCIDENT_SUMMARY_PATH}"

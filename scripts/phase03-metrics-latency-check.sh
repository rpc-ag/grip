#!/usr/bin/env bash
set -euo pipefail

ARTIFACT_DIR="${ARTIFACT_DIR:-ci-artifacts/phase03-latency-cardinality}"
REPORT_PATH="${REPORT_PATH:-${ARTIFACT_DIR}/phase03-latency-attribution-report.md}"
TEST_LOG_PATH="${ARTIFACT_DIR}/phase03-metrics-latency-tests.log"

mkdir -p "${ARTIFACT_DIR}"

PHASE03_LATENCY_ATTRIBUTION_REPORT_PATH="${REPORT_PATH}" \
cargo test \
  --test phase03_metric_label_policy \
  --test phase03_latency_attribution \
  --test metrics_schema_snapshot \
  --test transport_persistence_metrics_exporter \
  --test phase03_telemetry_schema_doc \
  --test phase03_metrics_latency_docs \
  --test phase03_metrics_latency_runner \
  -- --test-threads=1 \
  >"${TEST_LOG_PATH}" 2>&1

if [[ ! -f "${REPORT_PATH}" ]]; then
  echo "expected latency attribution report at ${REPORT_PATH}" >&2
  exit 1
fi

cat "${REPORT_PATH}"

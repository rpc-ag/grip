#!/usr/bin/env bash
set -euo pipefail

ARTIFACT_DIR="${ARTIFACT_DIR:-ci-artifacts/phase04-observability-instrumentation}"
REPORT_PATH="${REPORT_PATH:-${ARTIFACT_DIR}/phase04-observability-instrumentation-report.md}"
TEST_LOG_PATH="${ARTIFACT_DIR}/phase04-observability-instrumentation-tests.log"
RUN_DATE="$(date -u +%Y-%m-%d)"

mkdir -p "${ARTIFACT_DIR}"

cargo test \
  --test phase03_metric_label_policy \
  --test phase03_metrics_latency_docs \
  --test phase03_telemetry_schema_doc \
  --test metrics_schema_snapshot \
  --test metrics_dashboard_compatibility \
  --test phase04_observability_profile_split \
  --test phase04_observability_profile_split_doc \
  --test phase04_observability_profile_split_runner \
  --test spawn_instrumentation \
  --test spawn_instrumentation_doc \
  --test phase04_observability_instrumentation_closure_doc \
  --test phase04_observability_instrumentation_closure_runner \
  -- --test-threads=1 \
  >"${TEST_LOG_PATH}" 2>&1

cat >"${REPORT_PATH}" <<EOF
# Phase 04 Observability + Instrumentation Closure Report

- Date (UTC): \`${RUN_DATE}\`
- Status: PASS
- DoD item 21 (cost-safe high-cardinality controls + telemetry contract): PASS
- DoD item 24 (continuous async task instrumentation contract enforcement): PASS
- Verification command:
  - \`cargo test --test phase03_metric_label_policy --test phase03_metrics_latency_docs --test phase03_telemetry_schema_doc --test metrics_schema_snapshot --test metrics_dashboard_compatibility --test phase04_observability_profile_split --test phase04_observability_profile_split_doc --test phase04_observability_profile_split_runner --test spawn_instrumentation --test spawn_instrumentation_doc --test phase04_observability_instrumentation_closure_doc --test phase04_observability_instrumentation_closure_runner -- --test-threads=1\`
- Test log: \`${TEST_LOG_PATH}\`
EOF

cat "${REPORT_PATH}"

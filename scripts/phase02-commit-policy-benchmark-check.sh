#!/usr/bin/env bash
set -euo pipefail

ARTIFACT_DIR="${ARTIFACT_DIR:-ci-artifacts/phase02-commit-policy}"
PHASE02_COMMIT_POLICY_BENCHMARK_REPORT_PATH="${PHASE02_COMMIT_POLICY_BENCHMARK_REPORT_PATH:-${ARTIFACT_DIR}/commit-policy-benchmark-report.md}"
TEST_LOG_PATH="${ARTIFACT_DIR}/phase02-commit-policy-benchmark-tests.log"

mkdir -p "${ARTIFACT_DIR}"

PHASE02_COMMIT_POLICY_BENCHMARK_REPORT_PATH="${PHASE02_COMMIT_POLICY_BENCHMARK_REPORT_PATH}" \
cargo test \
  --test commit_policy_benchmark \
  --test transport_persistence_metrics_exporter \
  --test transport_persistence_metrics_exporter_doc \
  --test phase02_commit_policy_benchmark_doc \
  --test phase02_commit_policy_benchmark_runner \
  -- --test-threads=1 \
  >"${TEST_LOG_PATH}" 2>&1

if [[ ! -f "${PHASE02_COMMIT_POLICY_BENCHMARK_REPORT_PATH}" ]]; then
  echo "expected commit-policy benchmark report at ${PHASE02_COMMIT_POLICY_BENCHMARK_REPORT_PATH}" >&2
  exit 1
fi

cat "${PHASE02_COMMIT_POLICY_BENCHMARK_REPORT_PATH}"

#!/usr/bin/env bash
set -euo pipefail

ARTIFACT_DIR="${ARTIFACT_DIR:-ci-artifacts/phase04-consistency-contract}"
REPORT_PATH="${REPORT_PATH:-${ARTIFACT_DIR}/phase04-consistency-contract-report.md}"
TEST_LOG_PATH="${ARTIFACT_DIR}/phase04-consistency-contract-tests.log"
RUN_DATE="$(date -u +%Y-%m-%d)"

mkdir -p "${ARTIFACT_DIR}"

cargo test \
  --test phase04_consistency_contract_validation \
  --test phase04_consistency_contract_validation_runner \
  --test phase04_consistency_contract_validation_doc \
  -- --test-threads=1 \
  >"${TEST_LOG_PATH}" 2>&1

cat >"${REPORT_PATH}" <<EOF
# Phase 04 Consistency Contract Validation Report

- Date (UTC): \`${RUN_DATE}\`
- Status: PASS
- Strong consistency contract under partition/failover: PASS
- Eventual consistency convergence contract under partition/failover: PASS
- Non-replicated consistency contract under partition/failover: PASS
- Verification command:
  - \`cargo test --test phase04_consistency_contract_validation --test phase04_consistency_contract_validation_runner --test phase04_consistency_contract_validation_doc -- --test-threads=1\`
- Test log: \`${TEST_LOG_PATH}\`
EOF

cat "${REPORT_PATH}"

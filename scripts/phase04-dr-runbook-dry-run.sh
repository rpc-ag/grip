#!/usr/bin/env bash
set -euo pipefail

ARTIFACT_DIR="${ARTIFACT_DIR:-ci-artifacts/phase04-dr-runbook}"
REPORT_PATH="${REPORT_PATH:-${ARTIFACT_DIR}/phase04-dr-runbook-dry-run-report.md}"
TEST_LOG_PATH="${ARTIFACT_DIR}/phase04-dr-runbook-tests.log"
DRY_RUN_DATE="$(date -u +%Y-%m-%d)"

mkdir -p "${ARTIFACT_DIR}"

cargo test \
  --test phase04_dr_runbook_automation \
  --test phase04_dr_runbook_automation_runner \
  --test phase04_dr_runbook_automation_doc \
  --test phase04_region_registry_health_dissemination \
  --test phase04_weighted_routing_strategy \
  -- --test-threads=1 \
  >"${TEST_LOG_PATH}" 2>&1

cat >"${REPORT_PATH}" <<EOF
# Phase 04 DR Runbook Dry Run Report

- Date (UTC): \`${DRY_RUN_DATE}\`
- Status: PASS
- Region evacuation drill: PASS
- Traffic cutover drill: PASS
- Region rejoin drill: PASS
- Verification command:
  - \`cargo test --test phase04_dr_runbook_automation --test phase04_dr_runbook_automation_runner --test phase04_dr_runbook_automation_doc --test phase04_region_registry_health_dissemination --test phase04_weighted_routing_strategy -- --test-threads=1\`
- Test log: \`${TEST_LOG_PATH}\`
EOF

cat "${REPORT_PATH}"

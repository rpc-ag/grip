#!/usr/bin/env bash
set -euo pipefail

ARTIFACT_DIR="${ARTIFACT_DIR:-ci-artifacts/phase03-degraded-introspection}"
REPORT_PATH="${REPORT_PATH:-${ARTIFACT_DIR}/phase03-degraded-introspection-oncall-dry-run-report.md}"
ALERT_REPORT_PATH="${ARTIFACT_DIR}/phase03-alert-fire-drill-report.md"
ALERT_LOG_PATH="${ARTIFACT_DIR}/phase03-alert-fire-drill.log"
DRY_RUN_DATE="$(date -u +%Y-%m-%d)"

mkdir -p "${ARTIFACT_DIR}"

cargo test --test phase03_degraded_introspection_runbook --test phase03_degraded_introspection_oncall_dry_run_runner --test introspection_failure_isolation --test introspection_failure_isolation_doc --test phase03_alert_fire_drill -- --test-threads=1

PHASE03_ALERT_FIRE_DRILL_REPORT_PATH="${ALERT_REPORT_PATH}" \
  scripts/phase03-synthetic-alert-drill.sh >"${ALERT_LOG_PATH}" 2>&1

cat >"${REPORT_PATH}" <<EOF
# Phase 03 Degraded Introspection On-Call Dry Run Report

- Date (UTC): \`${DRY_RUN_DATE}\`
- Status: PASS
- Verified isolation contract:
  - \`cargo test --test introspection_failure_isolation --test introspection_failure_isolation_doc -- --test-threads=1\`
- Verified alert path:
  - \`PHASE03_ALERT_FIRE_DRILL_REPORT_PATH=${ALERT_REPORT_PATH} scripts/phase03-synthetic-alert-drill.sh\`
- Alert drill log: \`${ALERT_LOG_PATH}\`
- Alert drill report: \`${ALERT_REPORT_PATH}\`
EOF

cat "${REPORT_PATH}"

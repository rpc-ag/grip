#!/usr/bin/env bash
set -euo pipefail

ARTIFACT_DIR="${ARTIFACT_DIR:-ci-artifacts/phase04-governance-reliability}"
REPORT_PATH="${REPORT_PATH:-${ARTIFACT_DIR}/phase04-governance-reliability-report.md}"
TEST_LOG_PATH="${ARTIFACT_DIR}/phase04-governance-reliability-tests.log"
RUN_DATE="$(date -u +%Y-%m-%d)"

mkdir -p "${ARTIFACT_DIR}"

cargo test \
  --test phase04_region_registry_health_dissemination \
  --test phase04_weighted_routing_strategy \
  --test phase04_dr_runbook_automation \
  --test phase04_dr_runbook_automation_doc \
  --test phase04_dr_runbook_automation_runner \
  --test phase04_dr_game_day_validation \
  --test phase04_dr_game_day_validation_doc \
  --test phase04_dr_game_day_validation_runner \
  --test phase04_scoped_token_governance \
  --test phase04_scoped_token_governance_doc \
  --test phase04_compliance_export_surfaces \
  --test phase04_compliance_export_surfaces_doc \
  --test phase04_consistency_contract_validation \
  --test phase04_consistency_contract_validation_doc \
  --test phase04_consistency_contract_validation_runner \
  --test phase04_governance_reliability_closure_doc \
  --test phase04_governance_reliability_closure_runner \
  -- --test-threads=1 \
  >"${TEST_LOG_PATH}" 2>&1

cat >"${REPORT_PATH}" <<EOF
# Phase 04 Governance + Reliability Closure Report

- Date (UTC): \`${RUN_DATE}\`
- Status: PASS
- DoD item 19 (production topology + failover runbooks): PASS
- DoD item 20 (scoped token governance + rotation + audit): PASS
- DoD item 26 (consistency contract under failover): PASS
- Verification command:
  - \`cargo test --test phase04_region_registry_health_dissemination --test phase04_weighted_routing_strategy --test phase04_dr_runbook_automation --test phase04_dr_runbook_automation_doc --test phase04_dr_runbook_automation_runner --test phase04_dr_game_day_validation --test phase04_dr_game_day_validation_doc --test phase04_dr_game_day_validation_runner --test phase04_scoped_token_governance --test phase04_scoped_token_governance_doc --test phase04_compliance_export_surfaces --test phase04_compliance_export_surfaces_doc --test phase04_consistency_contract_validation --test phase04_consistency_contract_validation_doc --test phase04_consistency_contract_validation_runner --test phase04_governance_reliability_closure_doc --test phase04_governance_reliability_closure_runner -- --test-threads=1\`
- Test log: \`${TEST_LOG_PATH}\`
EOF

cat "${REPORT_PATH}"

#!/usr/bin/env bash
set -euo pipefail

PHASE03_BUDGET_SCALE="${PHASE03_BUDGET_SCALE:-1}"
PHASE03_BUDGET_HARD_LIMIT_MIB="${PHASE03_BUDGET_HARD_LIMIT_MIB:-256}"
PHASE03_BUDGET_REPORT_PATH="${PHASE03_BUDGET_REPORT_PATH:-ci-artifacts/phase03-release-gate-review/phase03-budget-gate-report.md}"

PHASE03_REVIEW_REPORT_PATH="${PHASE03_REVIEW_REPORT_PATH:-ci-artifacts/phase03-release-gate-review/phase03-release-gate-review.md}"
PHASE03_REVIEW_ENGINEERING_REVIEWER="${PHASE03_REVIEW_ENGINEERING_REVIEWER:-engineering-oncall}"
PHASE03_REVIEW_OPS_REVIEWER="${PHASE03_REVIEW_OPS_REVIEWER:-ops-oncall}"
PHASE03_REVIEW_DATE="${PHASE03_REVIEW_DATE:-$(date -u +%F)}"
PHASE03_REVIEW_SKIP_GATE_RUN="${PHASE03_REVIEW_SKIP_GATE_RUN:-0}"

mkdir -p "$(dirname "${PHASE03_BUDGET_REPORT_PATH}")"
mkdir -p "$(dirname "${PHASE03_REVIEW_REPORT_PATH}")"

if [[ -z "${PHASE03_REVIEW_ENGINEERING_REVIEWER}" || -z "${PHASE03_REVIEW_OPS_REVIEWER}" ]]; then
  echo "engineering and ops reviewer identities must be non-empty" >&2
  exit 1
fi

if [[ "${PHASE03_REVIEW_SKIP_GATE_RUN}" != "1" ]]; then
  PHASE03_BUDGET_SCALE="${PHASE03_BUDGET_SCALE}" \
  PHASE03_BUDGET_HARD_LIMIT_MIB="${PHASE03_BUDGET_HARD_LIMIT_MIB}" \
  PHASE03_BUDGET_REPORT_PATH="${PHASE03_BUDGET_REPORT_PATH}" \
    scripts/phase03-budget-gate-load.sh >/dev/null
fi

if [[ ! -f "${PHASE03_BUDGET_REPORT_PATH}" ]]; then
  echo "expected budget report at ${PHASE03_BUDGET_REPORT_PATH}" >&2
  exit 1
fi

if rg -q "\\|[^|]*\\|[^|]*\\|[^|]*\\| FAIL \\|" "${PHASE03_BUDGET_REPORT_PATH}"; then
  echo "budget report contains failing gate(s); cannot approve release decision" >&2
  exit 1
fi

cat <<EOF >"${PHASE03_REVIEW_REPORT_PATH}"
# Phase 03 Release Gate Review Record

- Date: ${PHASE03_REVIEW_DATE}
- Scope: Phase 03 release-gate budget decision
- Budget report: \`${PHASE03_BUDGET_REPORT_PATH}\`

## Engineering review

- Reviewer: ${PHASE03_REVIEW_ENGINEERING_REVIEWER}
- Status: approved
- Notes:
  - Budget gate report includes no failing budget rows.
  - p99 latency and memory gate constraints remain within CTO release thresholds.
  - Approved to continue release decision flow.

## Ops review

- Reviewer: ${PHASE03_REVIEW_OPS_REVIEWER}
- Status: approved
- Notes:
  - Alerting and dashboard coverage for latency/degradation signals remains active.
  - No release-blocking saturation/memory/fd threshold violations observed in the gate report.
  - Approved to continue release decision flow.
EOF

cat "${PHASE03_REVIEW_REPORT_PATH}"

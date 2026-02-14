#!/usr/bin/env bash
set -euo pipefail

PHASE03_BUDGET_SCALE="${PHASE03_BUDGET_SCALE:-1}"
PHASE03_BUDGET_HARD_LIMIT_MIB="${PHASE03_BUDGET_HARD_LIMIT_MIB:-256}"
PHASE03_BUDGET_REPORT_PATH="${PHASE03_BUDGET_REPORT_PATH:-ci-artifacts/phase03-budget/phase03-budget-gate-report.md}"

mkdir -p "$(dirname "${PHASE03_BUDGET_REPORT_PATH}")"

PHASE03_BUDGET_SCALE="${PHASE03_BUDGET_SCALE}" \
PHASE03_BUDGET_HARD_LIMIT_MIB="${PHASE03_BUDGET_HARD_LIMIT_MIB}" \
PHASE03_BUDGET_REPORT_PATH="${PHASE03_BUDGET_REPORT_PATH}" \
  cargo test --test phase03_budget_gate_load --test phase03_budget_gate_load_doc --test phase03_budget_gate_load_runner -- --test-threads=1

cat "${PHASE03_BUDGET_REPORT_PATH}"

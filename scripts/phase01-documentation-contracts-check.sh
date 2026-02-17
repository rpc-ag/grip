#!/usr/bin/env bash
set -euo pipefail

ARTIFACT_DIR="${ARTIFACT_DIR:-ci-artifacts/phase01-documentation-contracts}"
REPORT_PATH="${REPORT_PATH:-${ARTIFACT_DIR}/phase01-documentation-contracts-report.md}"
TEST_LOG_PATH="${ARTIFACT_DIR}/phase01-documentation-contracts-tests.log"

mkdir -p "${ARTIFACT_DIR}"

{
  cargo test \
    --test phase01_actor_ownership_capacity_doc \
    --test overload_tiering_adr \
    --test global_resource_budget_adr \
    --test supervision_policy_adr \
    --test lock_hierarchy_policy_doc \
    --test queue_capacity_runbook_doc \
    --test shutdown_runbook_doc \
    --test actor_ownership_adr \
    --test adr_structure \
    --test phase01_documentation_contracts_doc \
    --test phase01_documentation_contracts_runner \
    -- --test-threads=1
} >"${TEST_LOG_PATH}" 2>&1

cat <<'EOF_REPORT' >"${REPORT_PATH}"
# Phase 01 Documentation Contracts Closure Report

- Result: PASS
- Scope:
  - actor ownership and queue capacity architecture note with boundary overflow strategy
  - overload tiering ADR coverage for control-plane/data-plane/telemetry/introspection/replay
  - global resource budget formulas and validation contract
  - supervision policy ADR and escalation semantics
  - lock hierarchy policy and no-lock-across-await rule
  - shutdown state lifecycle diagram in operator runbook

## Verification

```bash
cargo test --test phase01_actor_ownership_capacity_doc --test overload_tiering_adr --test global_resource_budget_adr --test supervision_policy_adr --test lock_hierarchy_policy_doc --test queue_capacity_runbook_doc --test shutdown_runbook_doc --test actor_ownership_adr --test adr_structure --test phase01_documentation_contracts_doc --test phase01_documentation_contracts_runner -- --test-threads=1
```
EOF_REPORT

cat "${REPORT_PATH}"

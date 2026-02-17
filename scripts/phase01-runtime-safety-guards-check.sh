#!/usr/bin/env bash
set -euo pipefail

ARTIFACT_DIR="${ARTIFACT_DIR:-ci-artifacts/phase01-runtime-safety-guards}"
REPORT_PATH="${REPORT_PATH:-${ARTIFACT_DIR}/phase01-runtime-safety-guards-report.md}"
TEST_LOG_PATH="${ARTIFACT_DIR}/phase01-runtime-safety-guards-tests.log"

mkdir -p "${ARTIFACT_DIR}"

{
  cargo test \
    --test config_budget_validation \
    --test supervision_policy \
    --test fairness_starvation \
    --test saturation_guardrail \
    --test isolation_pool_saturation \
    --test phase01_runtime_safety_guards_doc \
    --test phase01_runtime_safety_guards_runner \
    -- --test-threads=1
} >"${TEST_LOG_PATH}" 2>&1

cat <<'EOF_REPORT' >"${REPORT_PATH}"
# Phase 01 Runtime Safety Guards Closure Report

- Result: PASS
- Scope:
  - resource budget math and invalid-capacity validation
  - supervision fatal/restart/escalate policy coverage
  - starvation-resistant fairness queue behavior under noisy peers
  - sustained queue saturation guardrails (`>90%` warning, `>95%` degraded)
  - isolation-pool saturation detection and overload signaling

## Verification

```bash
cargo test --test config_budget_validation --test supervision_policy --test fairness_starvation --test saturation_guardrail --test isolation_pool_saturation --test phase01_runtime_safety_guards_doc --test phase01_runtime_safety_guards_runner -- --test-threads=1
```
EOF_REPORT

cat "${REPORT_PATH}"

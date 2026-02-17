#!/usr/bin/env bash
set -euo pipefail

ARTIFACT_DIR="${ARTIFACT_DIR:-ci-artifacts/phase01-runtime-safety-hooks-core}"
REPORT_PATH="${REPORT_PATH:-${ARTIFACT_DIR}/phase01-runtime-safety-hooks-core-report.md}"
TEST_LOG_PATH="${ARTIFACT_DIR}/phase01-runtime-safety-hooks-core-tests.log"

mkdir -p "${ARTIFACT_DIR}"

{
  cargo test \
    --test control_plane_ingress_fairness \
    --test fairness_starvation \
    --test isolation_pool_contract \
    --test isolation_pool_saturation \
    --test runtime_budget_contract \
    --test budget_invariant_metrics \
    --test phase01_runtime_safety_hooks_core_doc \
    --test phase01_runtime_safety_hooks_core_runner \
    -- --test-threads=1
} >"${TEST_LOG_PATH}" 2>&1

cat <<'EOF_REPORT' >"${REPORT_PATH}"
# Phase 01 Runtime Safety Hooks Core Closure Report

- Result: PASS
- Scope:
  - control-plane ingress fairness hooks (per-session queue quota + token bucket)
  - isolation-pool set contract and saturation overload signaling
  - runtime budget invariant metric signals and deterministic ceiling assertions

## Verification

```bash
cargo test --test control_plane_ingress_fairness --test fairness_starvation --test isolation_pool_contract --test isolation_pool_saturation --test runtime_budget_contract --test budget_invariant_metrics --test phase01_runtime_safety_hooks_core_doc --test phase01_runtime_safety_hooks_core_runner -- --test-threads=1
```
EOF_REPORT

cat "${REPORT_PATH}"

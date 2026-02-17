#!/usr/bin/env bash
set -euo pipefail

ARTIFACT_DIR="${ARTIFACT_DIR:-ci-artifacts/phase01-runtime-policy-core}"
REPORT_PATH="${REPORT_PATH:-${ARTIFACT_DIR}/phase01-runtime-policy-core-report.md}"
TEST_LOG_PATH="${ARTIFACT_DIR}/phase01-runtime-policy-core-tests.log"

mkdir -p "${ARTIFACT_DIR}"

{
  cargo test \
    --test config_budget_validation \
    --test runtime_budget_contract \
    --test supervision_policy \
    --test actor_supervision_wiring \
    --test mailbox_mode_transitions \
    --test overload_tiering_runtime_scaffold \
    --test phase01_runtime_policy_core_doc \
    --test phase01_runtime_policy_core_runner \
    -- --test-threads=1
} >"${TEST_LOG_PATH}" 2>&1

cat <<'EOF_REPORT' >"${REPORT_PATH}"
# Phase 01 Runtime Policy Core Closure Report

- Result: PASS
- Scope:
  - central resource budget contract and mailbox capacity derivation
  - per-worker supervision strategy wiring and deterministic failure decisions
  - explicit mailbox mode transitions with deterministic rejection semantics
  - overload tier class scaffold and action routing contract

## Verification

```bash
cargo test --test config_budget_validation --test runtime_budget_contract --test supervision_policy --test actor_supervision_wiring --test mailbox_mode_transitions --test overload_tiering_runtime_scaffold --test phase01_runtime_policy_core_doc --test phase01_runtime_policy_core_runner -- --test-threads=1
```
EOF_REPORT

cat "${REPORT_PATH}"

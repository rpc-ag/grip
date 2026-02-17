#!/usr/bin/env bash
set -euo pipefail

ARTIFACT_DIR="${ARTIFACT_DIR:-ci-artifacts/phase01-devops-delivery-core}"
REPORT_PATH="${REPORT_PATH:-${ARTIFACT_DIR}/phase01-devops-delivery-core-report.md}"
TEST_LOG_PATH="${ARTIFACT_DIR}/phase01-devops-delivery-core-tests.log"

mkdir -p "${ARTIFACT_DIR}"

{
  cargo test \
    --test rust_house_gates_ci \
    --test async_debug_profile_tooling \
    --test feature_profiles_doc \
    --test phase01_devops_delivery_core_doc \
    --test phase01_devops_delivery_core_runner \
    -- --test-threads=1
} >"${TEST_LOG_PATH}" 2>&1

cat <<'EOF_REPORT' >"${REPORT_PATH}"
# Phase 01 DevOps Delivery Core Closure Report

- Result: PASS
- Scope:
  - rust-house CI gate wiring for `fmt`, `clippy -D warnings`, and test pipeline
  - explicit overflow-check profile usage in CI (`ci-overflow`)
  - shutdown/overflow trace artifact upload contract on failures
  - async-debug profile wiring and `tokio-console` operator runbook coverage

## Verification

```bash
cargo test --test rust_house_gates_ci --test async_debug_profile_tooling --test feature_profiles_doc --test phase01_devops_delivery_core_doc --test phase01_devops_delivery_core_runner -- --test-threads=1
```
EOF_REPORT

cat "${REPORT_PATH}"

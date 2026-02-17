#!/usr/bin/env bash
set -euo pipefail

ARTIFACT_DIR="${ARTIFACT_DIR:-ci-artifacts/phase01-runtime-diagnostics-instrumentation-core}"
REPORT_PATH="${REPORT_PATH:-${ARTIFACT_DIR}/phase01-runtime-diagnostics-instrumentation-core-report.md}"
TEST_LOG_PATH="${ARTIFACT_DIR}/phase01-runtime-diagnostics-instrumentation-core-tests.log"

mkdir -p "${ARTIFACT_DIR}"

{
  cargo test \
    --test error_taxonomy \
    --test error_taxonomy_doc \
    --test operator_error_snapshot \
    --test runtime_diagnostics_metadata \
    --test spawn_instrumentation \
    --test spawn_instrumentation_doc \
    --test phase01_runtime_diagnostics_instrumentation_core_doc \
    --test phase01_runtime_diagnostics_instrumentation_core_runner \
    -- --test-threads=1
} >"${TEST_LOG_PATH}" 2>&1

cat <<'EOF_REPORT' >"${REPORT_PATH}"
# Phase 01 Runtime Diagnostics + Instrumentation Core Closure Report

- Result: PASS
- Scope:
  - operator-facing `miette` diagnostic metadata for domain/runtime error surfaces
  - spawn wrapper instrumentation enforcement for `task_name` + `parent_id`
  - direct `tokio::spawn` prohibition in phase-owned runtime modules

## Verification

```bash
cargo test --test error_taxonomy --test error_taxonomy_doc --test operator_error_snapshot --test runtime_diagnostics_metadata --test spawn_instrumentation --test spawn_instrumentation_doc --test phase01_runtime_diagnostics_instrumentation_core_doc --test phase01_runtime_diagnostics_instrumentation_core_runner -- --test-threads=1
```
EOF_REPORT

cat "${REPORT_PATH}"

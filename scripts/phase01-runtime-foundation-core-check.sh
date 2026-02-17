#!/usr/bin/env bash
set -euo pipefail

ARTIFACT_DIR="${ARTIFACT_DIR:-ci-artifacts/phase01-runtime-foundation-core}"
REPORT_PATH="${REPORT_PATH:-${ARTIFACT_DIR}/phase01-runtime-foundation-core-report.md}"
TEST_LOG_PATH="${ARTIFACT_DIR}/phase01-runtime-foundation-core-tests.log"

mkdir -p "${ARTIFACT_DIR}"

{
  cargo test domain::id::tests --lib -- --test-threads=1
  cargo test runtime::actor_graph::tests::core_workers_compile_against_actor_trait --lib -- --test-threads=1
  cargo test \
    --test typestate_api \
    --test error_taxonomy \
    --test operator_error_snapshot \
    --test actor_skeleton_graph \
    --test actor_overflow \
    --test overload_response_mapping \
    --test shutdown_coordinator \
    --test phase01_runtime_foundation_core_doc \
    --test phase01_runtime_foundation_core_runner \
    -- --test-threads=1
} >"${TEST_LOG_PATH}" 2>&1

cat <<'EOF_REPORT' >"${REPORT_PATH}"
# Phase 01 Runtime Foundation Core Closure Report

- Result: PASS
- Scope:
  - domain identifier newtypes and invariant enforcement
  - typestate transition safety (compile-time and typed runtime errors)
  - operator-facing `GripError` taxonomy and diagnostics
  - shared `Actor` trait usage across control-plane worker graph
  - deterministic overflow mapping and explicit overload responses
  - graceful shutdown coordinator with forced-timeout fallback

## Verification

```bash
cargo test domain::id::tests --lib -- --test-threads=1
cargo test runtime::actor_graph::tests::core_workers_compile_against_actor_trait --lib -- --test-threads=1
cargo test --test typestate_api --test error_taxonomy --test operator_error_snapshot --test actor_skeleton_graph --test actor_overflow --test overload_response_mapping --test shutdown_coordinator --test phase01_runtime_foundation_core_doc --test phase01_runtime_foundation_core_runner -- --test-threads=1
```
EOF_REPORT

cat "${REPORT_PATH}"

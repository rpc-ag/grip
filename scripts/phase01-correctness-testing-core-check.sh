#!/usr/bin/env bash
set -euo pipefail

ARTIFACT_DIR="${ARTIFACT_DIR:-ci-artifacts/phase01-correctness-testing-core}"
REPORT_PATH="${REPORT_PATH:-${ARTIFACT_DIR}/phase01-correctness-testing-core-report.md}"
TEST_LOG_PATH="${ARTIFACT_DIR}/phase01-correctness-testing-core-tests.log"

mkdir -p "${ARTIFACT_DIR}"

{
  cargo test domain::connection_fsm::tests --lib -- --test-threads=1
  cargo test \
    --test actor_overflow \
    --test shutdown_coordinator \
    --test bounded_memory_soak \
    --test typestate_api \
    --test spawn_instrumentation \
    --test phase01_correctness_testing_core_doc \
    --test phase01_correctness_testing_core_runner \
    -- --test-threads=1
} >"${TEST_LOG_PATH}" 2>&1

cat <<'EOF_REPORT' >"${REPORT_PATH}"
# Phase 01 Correctness Testing Core Closure Report

- Result: PASS
- Scope:
  - connection state-machine and illegal-transition assertions
  - actor overflow deterministic rejection behavior
  - graceful/forced-timeout shutdown integration behavior
  - bounded-memory soak profile checks
  - typestate compile-time/runtime guarantees
  - runtime spawn instrumentation contract checks

## Verification

```bash
cargo test domain::connection_fsm::tests --lib -- --test-threads=1
cargo test --test actor_overflow --test shutdown_coordinator --test bounded_memory_soak --test typestate_api --test spawn_instrumentation --test phase01_correctness_testing_core_doc --test phase01_correctness_testing_core_runner -- --test-threads=1
```
EOF_REPORT

cat "${REPORT_PATH}"

#!/usr/bin/env bash
set -euo pipefail

ARTIFACT_DIR="${ARTIFACT_DIR:-ci-artifacts/phase01-definition-of-done-core}"
REPORT_PATH="${REPORT_PATH:-${ARTIFACT_DIR}/phase01-definition-of-done-core-report.md}"
TEST_LOG_PATH="${ARTIFACT_DIR}/phase01-definition-of-done-core-tests.log"
STATIC_LOG_PATH="${ARTIFACT_DIR}/phase01-definition-of-done-core-static-checks.log"

mkdir -p "${ARTIFACT_DIR}"

{
  cargo fmt --all --check

  phase_owned_files=(
    "src/domain/id.rs"
    "src/domain/connection_fsm.rs"
    "src/error/mod.rs"
    "src/runtime/actor.rs"
    "src/runtime/actor_graph.rs"
    "src/runtime/budget.rs"
    "src/runtime/budget_invariants.rs"
    "src/runtime/fairness.rs"
    "src/runtime/ingress.rs"
    "src/runtime/isolation_pool.rs"
    "src/runtime/mailbox_mode.rs"
    "src/runtime/overload.rs"
    "src/runtime/saturation.rs"
    "src/runtime/supervision.rs"
    "src/runtime/task.rs"
  )

  for file in "${phase_owned_files[@]}"; do
    if sed '/#\[cfg(test)\]/,$d' "${file}" | rg -n '\.(unwrap|expect)\(' >/dev/null; then
      echo "found disallowed unwrap/expect in production section of ${file}"
      exit 1
    fi
  done

  direct_spawn_offenders="$(rg -n "tokio::spawn\\(" src/runtime src/domain src/error \
    --glob '!src/runtime/task.rs' || true)"
  if [[ -n "${direct_spawn_offenders}" ]]; then
    echo "found direct tokio::spawn usage in phase-owned modules:"
    echo "${direct_spawn_offenders}"
    exit 1
  fi
} >"${STATIC_LOG_PATH}" 2>&1

{
  cargo test \
    runtime::actor_graph::tests::core_workers_compile_against_actor_trait \
    --lib -- --test-threads=1
  cargo test \
    --test actor_skeleton_graph \
    --test actor_overflow \
    --test mailbox_mode_transitions \
    --test shutdown_coordinator \
    --test spawn_instrumentation \
    --test config_budget_validation \
    --test saturation_guardrail \
    --test rust_house_gates_ci \
    --test phase01_definition_of_done_core_doc \
    --test phase01_definition_of_done_core_runner \
    -- --test-threads=1
} >"${TEST_LOG_PATH}" 2>&1

cat <<'EOF_REPORT' >"${REPORT_PATH}"
# Phase 01 Definition of Done Core Closure Report

- Result: PASS
- Scope:
  - production runtime/domain no-`unwrap`/`expect` static gate
  - actor capacity + overflow determinism
  - shared actor trait contract
  - explicit mailbox mode transitions
  - shutdown cancellation + forced-timeout behavior
  - spawn instrumentation (`task_name`, `parent_id`) contract
  - resource-budget invalid-combination rejection
  - sustained saturation warning/degrade guardrails
  - CI rustfmt/clippy gate contract

## Verification

```bash
cargo fmt --all --check
bash scripts/phase01-definition-of-done-core-check.sh
cargo test runtime::actor_graph::tests::core_workers_compile_against_actor_trait --lib -- --test-threads=1
cargo test --test actor_skeleton_graph --test actor_overflow --test mailbox_mode_transitions --test shutdown_coordinator --test spawn_instrumentation --test config_budget_validation --test saturation_guardrail --test rust_house_gates_ci --test phase01_definition_of_done_core_doc --test phase01_definition_of_done_core_runner -- --test-threads=1
```
EOF_REPORT

cat "${REPORT_PATH}"

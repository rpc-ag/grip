#!/usr/bin/env bash
set -euo pipefail

ARTIFACT_DIR="${ARTIFACT_DIR:-ci-artifacts/phase02-docs-closure}"
REPORT_PATH="${REPORT_PATH:-${ARTIFACT_DIR}/phase02-docs-closure-report.md}"
TEST_LOG_PATH="${ARTIFACT_DIR}/phase02-docs-closure-tests.log"

mkdir -p "${ARTIFACT_DIR}"

cargo test \
  --test transport_adapter_parity_conformance \
  --test phase02_transport_golden_trace_doc \
  --test persistence_queue_backpressure_table_doc \
  --test phase02_commit_policy_benchmark_doc \
  --test phase02_replay_cap_operations_doc \
  --test operator_degraded_mode_runbook_doc \
  --test phase02_documentation_closure_runner \
  -- --test-threads=1 \
  >"${TEST_LOG_PATH}" 2>&1

cat <<'MD' >"${REPORT_PATH}"
# Phase 02 Documentation Closure Report

- Result: PASS
- Scope:
  - transport parity contract and protocol invariants
  - golden-trace conformance method with strict accepted diff policy
  - persistence queue capacities and overload policy matrix
  - `CommitPolicy` options and tuning guidance
  - replay cap defaults and operational impact
  - degraded-mode operator guidance (WS fallback + EMFILE)

## Verification

```bash
cargo test --test transport_adapter_parity_conformance --test phase02_transport_golden_trace_doc --test persistence_queue_backpressure_table_doc --test phase02_commit_policy_benchmark_doc --test phase02_replay_cap_operations_doc --test operator_degraded_mode_runbook_doc --test phase02_documentation_closure_runner -- --test-threads=1
```
MD

cat "${REPORT_PATH}"

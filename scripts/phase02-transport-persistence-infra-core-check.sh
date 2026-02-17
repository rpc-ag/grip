#!/usr/bin/env bash
set -euo pipefail

ARTIFACT_DIR="${ARTIFACT_DIR:-ci-artifacts/phase02-transport-persistence-infra-core}"
REPORT_PATH="${REPORT_PATH:-${ARTIFACT_DIR}/phase02-transport-persistence-infra-core-report.md}"
TEST_LOG_PATH="${ARTIFACT_DIR}/phase02-transport-persistence-infra-core-tests.log"

mkdir -p "${ARTIFACT_DIR}"

cargo test \
  --test quic_adapter_integration \
  --test ws_adapter_integration \
  --test transport_buffer_pool_doc \
  --test rkyv_metadata_schema \
  --test rkyv_validation_fuzz \
  --test data_plane_metadata_schema_doc \
  --test commit_policy_benchmark \
  --test phase02_commit_policy_benchmark_doc \
  --test phase02_commit_policy_benchmark_runner \
  --test phase02_replay_cap_enforcement \
  --test phase02_replay_cap_operations_doc \
  --test spawn_instrumentation \
  --test spawn_instrumentation_doc \
  --test phase02_transport_persistence_infra_core_doc \
  --test phase02_transport_persistence_infra_core_runner \
  -- --test-threads=1 >"${TEST_LOG_PATH}" 2>&1

cat <<'EOF_REPORT' >"${REPORT_PATH}"
# Phase 02 Transport/Persistence Infra Core Closure Report

- Result: PASS
- Scope:
  - transport buffer pool integration in QUIC/WS loops
  - `rkyv` metadata encode/decode version-gated validation
  - persistence `CommitPolicy` benchmarked latency contract
  - replay cap and bounded window enforcement
  - spawn instrumentation guard (`task_name`, `parent_id`)

## Verification

```bash
cargo test --test quic_adapter_integration --test ws_adapter_integration --test transport_buffer_pool_doc --test rkyv_metadata_schema --test rkyv_validation_fuzz --test data_plane_metadata_schema_doc --test commit_policy_benchmark --test phase02_commit_policy_benchmark_doc --test phase02_commit_policy_benchmark_runner --test phase02_replay_cap_enforcement --test phase02_replay_cap_operations_doc --test spawn_instrumentation --test spawn_instrumentation_doc --test phase02_transport_persistence_infra_core_doc --test phase02_transport_persistence_infra_core_runner -- --test-threads=1
```
EOF_REPORT

cat "${REPORT_PATH}"

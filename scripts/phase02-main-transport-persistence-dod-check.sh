#!/usr/bin/env bash
set -euo pipefail

PHASE02_MAIN_DOD_ARTIFACT_DIR="${PHASE02_MAIN_DOD_ARTIFACT_DIR:-ci-artifacts/phase02-main-dod}"
PHASE02_MAIN_DOD_REPORT_PATH="${PHASE02_MAIN_DOD_REPORT_PATH:-${PHASE02_MAIN_DOD_ARTIFACT_DIR}/phase02-main-dod-report.md}"
PHASE02_MAIN_DOD_TEST_LOG_PATH="${PHASE02_MAIN_DOD_ARTIFACT_DIR}/phase02-main-dod-tests.log"

mkdir -p "${PHASE02_MAIN_DOD_ARTIFACT_DIR}"

cargo test \
  --test quic_adapter_integration \
  --test ws_adapter_integration \
  --test transport_adapter_conformance_compile \
  --test transport_adapter_parity_conformance \
  --test persistence_write_actor \
  --test replay_chunk_streaming \
  --test replay_memory_bounds \
  --test packet_loss_chaos \
  --test reconnect_storm_multi_client \
  --test buffer_reuse_soak \
  --test rkyv_metadata_schema \
  --test data_plane_metadata_schema_doc \
  --test transport_persistence_metrics_exporter \
  --test commit_policy_benchmark \
  --test phase02_commit_policy_benchmark_doc \
  --test phase02_commit_policy_benchmark_runner \
  --test phase02_main_transport_persistence_dod_doc \
  --test phase02_main_transport_persistence_dod_runner \
  -- --test-threads=1 \
  >"${PHASE02_MAIN_DOD_TEST_LOG_PATH}" 2>&1

cat <<'EOF' >"${PHASE02_MAIN_DOD_REPORT_PATH}"
# Phase 02 Main Transport + Persistence DoD Report

- Result: PASS
- Scope:
  - QUIC primary path with flow-control profile coverage
  - WS fallback parity semantics and error mapping
  - bounded persistence/replay overflow behavior
  - replay first-byte and commit-latency metrics emitted on `/metrics`
  - packet-loss and reconnect-storm fault-injection coverage
  - pooled buffer lease usage on transport hot loops
  - `rkyv` metadata encode/decode with version/validation gates
  - QUIC/WS canonical golden-trace conformance
  - `CommitPolicy` benchmark evidence for p95/p99 commit-latency targets
  - replay hard-cap + window enforcement with memory bounds

## Verification

```bash
cargo test --test quic_adapter_integration --test ws_adapter_integration --test transport_adapter_conformance_compile --test transport_adapter_parity_conformance --test persistence_write_actor --test replay_chunk_streaming --test replay_memory_bounds --test packet_loss_chaos --test reconnect_storm_multi_client --test buffer_reuse_soak --test rkyv_metadata_schema --test data_plane_metadata_schema_doc --test transport_persistence_metrics_exporter --test commit_policy_benchmark --test phase02_commit_policy_benchmark_doc --test phase02_commit_policy_benchmark_runner --test phase02_main_transport_persistence_dod_doc --test phase02_main_transport_persistence_dod_runner -- --test-threads=1
```
EOF

cat "${PHASE02_MAIN_DOD_REPORT_PATH}"

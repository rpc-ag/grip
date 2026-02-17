#!/usr/bin/env bash
set -euo pipefail

ARTIFACT_DIR="${ARTIFACT_DIR:-ci-artifacts/phase02-resilience-regression}"
REPORT_PATH="${REPORT_PATH:-${ARTIFACT_DIR}/phase02-resilience-regression-report.md}"
TEST_LOG_PATH="${ARTIFACT_DIR}/phase02-resilience-regression-tests.log"

mkdir -p "${ARTIFACT_DIR}"

cargo test \
  --test packet_loss_chaos \
  --test packet_loss_chaos_doc \
  --test reconnect_storm_multi_client \
  --test reconnect_storm_multi_client_doc \
  --test persistence_crash_recovery \
  --test persistence_crash_recovery_doc \
  --test replay_memory_bounds \
  --test replay_memory_bounds_doc \
  --test buffer_reuse_soak \
  --test buffer_reuse_soak_doc \
  --test rkyv_metadata_schema \
  --test rkyv_validation_fuzz \
  --test rkyv_validation_fuzz_doc \
  --test transport_adapter_parity_conformance \
  --test transport_adapter_conformance_compile \
  --test phase02_transport_golden_trace_doc \
  --test phase02_resilience_regression_doc \
  --test phase02_resilience_regression_runner \
  -- --test-threads=1 \
  >"${TEST_LOG_PATH}" 2>&1

cat <<'EOF_REPORT' >"${REPORT_PATH}"
# Phase 02 Resilience/Regression Test Closure Report

- Result: PASS
- Scope:
  - packet-loss transport resiliency simulation
  - reconnect-storm bounded retry and queue-depth behavior
  - persistence crash-recovery and replay correctness
  - replay memory-bounds enforcement
  - allocator-churn regression via pooled buffer reuse soak
  - `rkyv` compatibility/validation rejection determinism
  - deterministic golden-trace parity conformance for QUIC/WS

## Verification

```bash
cargo test --test packet_loss_chaos --test packet_loss_chaos_doc --test reconnect_storm_multi_client --test reconnect_storm_multi_client_doc --test persistence_crash_recovery --test persistence_crash_recovery_doc --test replay_memory_bounds --test replay_memory_bounds_doc --test buffer_reuse_soak --test buffer_reuse_soak_doc --test rkyv_metadata_schema --test rkyv_validation_fuzz --test rkyv_validation_fuzz_doc --test transport_adapter_parity_conformance --test transport_adapter_conformance_compile --test phase02_transport_golden_trace_doc --test phase02_resilience_regression_doc --test phase02_resilience_regression_runner -- --test-threads=1
```
EOF_REPORT

cat "${REPORT_PATH}"

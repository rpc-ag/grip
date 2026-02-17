#!/usr/bin/env bash
set -euo pipefail

ARTIFACT_DIR="${ARTIFACT_DIR:-ci-artifacts/phase02-platform-delivery}"
REPORT_PATH="${REPORT_PATH:-${ARTIFACT_DIR}/phase02-platform-delivery-report.md}"
TEST_LOG_PATH="${ARTIFACT_DIR}/phase02-platform-delivery-tests.log"

mkdir -p "${ARTIFACT_DIR}"

cargo test \
  --test transport_profile_config \
  --test transport_profile_config_doc \
  --test transport_persistence_metrics_exporter \
  --test transport_persistence_metrics_exporter_doc \
  --test phase02_chaos_jobs_ci \
  --test phase02_chaos_jobs_doc \
  --test phase02_chaos_profile_runner \
  --test phase02_async_debug_profile_tooling \
  --test phase02_platform_delivery_closure_runner \
  -- --test-threads=1 \
  >"${TEST_LOG_PATH}" 2>&1

ARTIFACT_DIR="${ARTIFACT_DIR}/chaos-seeded" \
PHASE02_CHAOS_SEED="${PHASE02_CHAOS_SEED:-20260216}" \
REPORT_PATH="${ARTIFACT_DIR}/chaos-seeded/phase02-chaos-profile-report.md" \
bash scripts/phase02-chaos-profile-check.sh \
  >>"${TEST_LOG_PATH}" 2>&1

cat <<'MD' >"${REPORT_PATH}"
# Phase 02 Platform/Delivery Closure Report

- Result: PASS
- Scope:
  - environment-configured transport profiles (`dev/default/high-throughput`)
  - transport/persistence metrics exporter coverage
  - chaos CI/nightly hooks for packet loss + reconnect churn
  - async-debug profile wiring (`console-subscriber`)
  - deterministic chaos profile runner with seed capture/replay

## Verification

```bash
cargo test --test transport_profile_config --test transport_profile_config_doc --test transport_persistence_metrics_exporter --test transport_persistence_metrics_exporter_doc --test phase02_chaos_jobs_ci --test phase02_chaos_jobs_doc --test phase02_chaos_profile_runner --test phase02_async_debug_profile_tooling --test phase02_platform_delivery_closure_runner -- --test-threads=1
PHASE02_CHAOS_SEED=20260216 ARTIFACT_DIR=ci-artifacts/phase02-platform-delivery/chaos-seeded REPORT_PATH=ci-artifacts/phase02-platform-delivery/chaos-seeded/phase02-chaos-profile-report.md bash scripts/phase02-chaos-profile-check.sh
```
MD

cat "${REPORT_PATH}"

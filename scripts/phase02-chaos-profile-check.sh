#!/usr/bin/env bash
set -euo pipefail

ARTIFACT_DIR="${ARTIFACT_DIR:-ci-artifacts/phase02-chaos-profile}"
PHASE02_CHAOS_SEED="${PHASE02_CHAOS_SEED:-20260216}"
REPORT_PATH="${REPORT_PATH:-${ARTIFACT_DIR}/phase02-chaos-profile-report.md}"
TEST_LOG_PATH="${ARTIFACT_DIR}/phase02-chaos-profile-tests.log"

mkdir -p "${ARTIFACT_DIR}"
echo "${PHASE02_CHAOS_SEED}" > "${ARTIFACT_DIR}/chaos-seed.txt"

PHASE02_CHAOS_SEED="${PHASE02_CHAOS_SEED}" \
cargo test \
  --test packet_loss_chaos \
  --test reconnect_storm_multi_client \
  -- --test-threads=1 \
  >"${TEST_LOG_PATH}" 2>&1

cat <<EOF >"${REPORT_PATH}"
# Phase 02 Chaos Profile Report

- Result: PASS
- Seed: \`${PHASE02_CHAOS_SEED}\`
- Scope:
  - deterministic packet-loss chaos profile
  - deterministic reconnect-storm multi-client profile

## Verification

\`\`\`bash
PHASE02_CHAOS_SEED=${PHASE02_CHAOS_SEED} cargo test --test packet_loss_chaos --test reconnect_storm_multi_client -- --test-threads=1
\`\`\`
EOF

cat "${REPORT_PATH}"

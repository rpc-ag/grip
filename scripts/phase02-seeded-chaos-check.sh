#!/usr/bin/env bash
set -euo pipefail

ARTIFACT_DIR="${ARTIFACT_DIR:-ci-artifacts/phase02-seeded-chaos}"
PHASE02_CHAOS_SEED="${PHASE02_CHAOS_SEED:-20260216}"
REPORT_PATH="${REPORT_PATH:-${ARTIFACT_DIR}/phase02-seeded-chaos-report.md}"
TEST_LOG_PATH="${ARTIFACT_DIR}/phase02-seeded-chaos-tests.log"

mkdir -p "${ARTIFACT_DIR}"
echo "${PHASE02_CHAOS_SEED}" > "${ARTIFACT_DIR}/chaos-seed.txt"

PHASE02_CHAOS_SEED="${PHASE02_CHAOS_SEED}" \
cargo test \
  --test phase02_seeded_transport_persistence_chaos \
  --test phase02_replay_cap_enforcement \
  --test phase02_data_plane_version_migration \
  --test phase02_data_plane_version_migration_doc \
  --test phase02_replay_cap_operations_doc \
  --test phase02_seeded_chaos_doc \
  -- --test-threads=1 \
  >"${TEST_LOG_PATH}" 2>&1

cat <<EOF_REPORT >"${REPORT_PATH}"
# Phase 02 Seeded Chaos + Migration Test Report

- Result: PASS
- Seed: \`${PHASE02_CHAOS_SEED}\`
- Scope:
  - seeded transport/persistence chaos scenarios (delay/drop/reset_connection/slow_storage)
  - replay-cap enforcement (max_items hard cap + client-window behavior)
  - data-plane version migration matrix (current vs unsupported schema versions)
  - docs coverage for replay cap + metadata compatibility matrix

## Verification

\`\`\`bash
PHASE02_CHAOS_SEED=${PHASE02_CHAOS_SEED} cargo test --test phase02_seeded_transport_persistence_chaos --test phase02_replay_cap_enforcement --test phase02_data_plane_version_migration --test phase02_seeded_chaos_doc -- --test-threads=1
\`\`\`
Doc checks:
\`\`\`bash
cargo test --test phase02_data_plane_version_migration_doc --test phase02_replay_cap_operations_doc -- --test-threads=1
\`\`\`
EOF_REPORT

cat "${REPORT_PATH}"

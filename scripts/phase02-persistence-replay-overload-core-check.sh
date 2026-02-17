#!/usr/bin/env bash
set -euo pipefail

ARTIFACT_DIR="${ARTIFACT_DIR:-ci-artifacts/phase02-persistence-replay-overload-core}"
REPORT_PATH="${REPORT_PATH:-${ARTIFACT_DIR}/phase02-persistence-replay-overload-core-report.md}"
TEST_LOG_PATH="${ARTIFACT_DIR}/phase02-persistence-replay-overload-core-tests.log"

mkdir -p "${ARTIFACT_DIR}"

cargo test \
  --test persistence_write_actor \
  --test replay_chunk_streaming \
  --test overload_response_mapping \
  --test persistence_queue_backpressure_table_doc \
  --test phase02_persistence_replay_overload_core_doc \
  --test phase02_persistence_replay_overload_core_runner \
  -- --test-threads=1 >"${TEST_LOG_PATH}" 2>&1

cat <<'EOF_REPORT' >"${REPORT_PATH}"
# Phase 02 Persistence/Replay/Overload Core Closure Report

- Result: PASS
- Scope:
  - bounded persistence write actor integration with deterministic overflow
  - bounded replay chunk streaming with request normalization and timeout/cancel semantics
  - explicit overload mapping by boundary (ingress, persistence, replay)

## Verification

```bash
cargo test --test persistence_write_actor --test replay_chunk_streaming --test overload_response_mapping --test persistence_queue_backpressure_table_doc --test phase02_persistence_replay_overload_core_doc --test phase02_persistence_replay_overload_core_runner -- --test-threads=1
```
EOF_REPORT

cat "${REPORT_PATH}"

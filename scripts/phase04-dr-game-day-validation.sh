#!/usr/bin/env bash
set -euo pipefail

ARTIFACT_DIR="${ARTIFACT_DIR:-ci-artifacts/phase04-dr-game-day}"
REPORT_PATH="${REPORT_PATH:-${ARTIFACT_DIR}/phase04-dr-game-day-report.md}"
TEST_LOG_PATH="${ARTIFACT_DIR}/phase04-dr-game-day-tests.log"
RUN_DATE="$(date -u +%Y-%m-%d)"

mkdir -p "${ARTIFACT_DIR}"

cargo test \
  --test phase04_dr_game_day_validation \
  --test phase04_dr_game_day_validation_runner \
  --test phase04_dr_game_day_validation_doc \
  -- --test-threads=1 \
  >"${TEST_LOG_PATH}" 2>&1

cat >"${REPORT_PATH}" <<EOF
# Phase 04 DR Game Day Validation Report

- Date (UTC): \`${RUN_DATE}\`
- Status: PASS
- OSS objectives validated: RTO <= 30m, RPO <= 15m
- Enterprise objectives validated: RTO <= 10m, RPO <= 5m
- Scheduled cadence validation: PASS
- Verification command:
  - \`cargo test --test phase04_dr_game_day_validation --test phase04_dr_game_day_validation_runner --test phase04_dr_game_day_validation_doc -- --test-threads=1\`
- Test log: \`${TEST_LOG_PATH}\`
EOF

cat "${REPORT_PATH}"

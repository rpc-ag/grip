#!/usr/bin/env bash
set -euo pipefail

ARTIFACT_DIR="${ARTIFACT_DIR:-ci-artifacts/phase04-compatibility-adversarial}"
REPORT_PATH="${REPORT_PATH:-${ARTIFACT_DIR}/phase04-compatibility-adversarial-closure-report.md}"
COMPAT_ARTIFACT_DIR="${ARTIFACT_DIR}/compatibility"
ADVERSARIAL_ARTIFACT_DIR="${ARTIFACT_DIR}/adversarial"
COMPAT_REPORT_PATH="${COMPAT_ARTIFACT_DIR}/phase04-platform-compatibility-report.md"
ADVERSARIAL_REPORT_PATH="${ADVERSARIAL_ARTIFACT_DIR}/phase04-prolonged-adversarial-gates-report.md"
COMPAT_LOG_PATH="${ARTIFACT_DIR}/phase04-compatibility-check.log"
ADVERSARIAL_LOG_PATH="${ARTIFACT_DIR}/phase04-adversarial-check.log"
CLOSURE_TEST_LOG_PATH="${ARTIFACT_DIR}/phase04-closure-tests.log"
RUN_DATE="$(date -u +%Y-%m-%d)"

mkdir -p "${ARTIFACT_DIR}"

ARTIFACT_DIR="${COMPAT_ARTIFACT_DIR}" REPORT_PATH="${COMPAT_REPORT_PATH}" \
  bash scripts/phase04-platform-compatibility-report-check.sh >"${COMPAT_LOG_PATH}" 2>&1

ARTIFACT_DIR="${ADVERSARIAL_ARTIFACT_DIR}" REPORT_PATH="${ADVERSARIAL_REPORT_PATH}" \
  bash scripts/phase04-prolonged-adversarial-gates-check.sh >"${ADVERSARIAL_LOG_PATH}" 2>&1

cargo test \
  --test phase04_compatibility_adversarial_closure_doc \
  --test phase04_compatibility_adversarial_closure_runner \
  -- --test-threads=1 \
  >"${CLOSURE_TEST_LOG_PATH}" 2>&1

cat >"${REPORT_PATH}" <<EOF_REPORT
# Phase 04 Compatibility + Adversarial Closure Report

- Date (UTC): \`${RUN_DATE}\`
- Status: PASS
- DoD item 22 (platform compatibility report for migration scenarios + known gaps): PASS
- DoD item 23 (prolonged adversarial performance/security gates): PASS
- Verification commands:
  - \`bash scripts/phase04-platform-compatibility-report-check.sh\`
  - \`bash scripts/phase04-prolonged-adversarial-gates-check.sh\`
  - \`cargo test --test phase04_compatibility_adversarial_closure_doc --test phase04_compatibility_adversarial_closure_runner -- --test-threads=1\`
- Artifacts:
  - compatibility report: \`${COMPAT_REPORT_PATH}\`
  - adversarial gate report: \`${ADVERSARIAL_REPORT_PATH}\`
  - compatibility check log: \`${COMPAT_LOG_PATH}\`
  - adversarial check log: \`${ADVERSARIAL_LOG_PATH}\`
  - closure test log: \`${CLOSURE_TEST_LOG_PATH}\`
EOF_REPORT

cat "${REPORT_PATH}"

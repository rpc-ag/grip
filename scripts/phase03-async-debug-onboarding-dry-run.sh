#!/usr/bin/env bash
set -euo pipefail

ARTIFACT_DIR="${ARTIFACT_DIR:-ci-artifacts/phase03-async-debug-onboarding}"
LOG_PATH="${ARTIFACT_DIR}/grip-edge-startup.log"
REPORT_PATH="${REPORT_PATH:-${ARTIFACT_DIR}/phase03-async-debug-onboarding-report.md}"
STARTUP_TIMEOUT_SECONDS="${GRIP_PHASE03_ASYNC_DEBUG_STARTUP_TIMEOUT_SECONDS:-60}"

mkdir -p "${ARTIFACT_DIR}"

cargo test --test phase03_async_debug_runbook --test phase03_async_debug_onboarding_dry_run_runner -- --test-threads=1

PID=""
cleanup() {
  if [[ -n "${PID}" ]] && kill -0 "${PID}" >/dev/null 2>&1; then
    kill "${PID}" >/dev/null 2>&1 || true
    wait "${PID}" >/dev/null 2>&1 || true
  fi
}
trap cleanup EXIT

RUSTFLAGS="--cfg tokio_unstable" \
GRIP_PROFILE=debug \
GRIP_EDGE_LISTEN_ADDR=127.0.0.1:0 \
  cargo run --bin grip-edge >"${LOG_PATH}" 2>&1 &
PID=$!

found_console_log=0
for ((i = 0; i < STARTUP_TIMEOUT_SECONDS; i++)); do
  if grep -q "tokio-console runtime diagnostics enabled" "${LOG_PATH}"; then
    found_console_log=1
    break
  fi
  sleep 1
done

if [[ "${found_console_log}" -ne 1 ]]; then
  echo "tokio-console startup log not observed within ${STARTUP_TIMEOUT_SECONDS}s" >&2
  exit 1
fi

cat >"${REPORT_PATH}" <<EOF
# Phase 03 Async-Debug Onboarding Dry Run Report

- Status: PASS
- Startup timeout seconds: ${STARTUP_TIMEOUT_SECONDS}
- Verified startup log: \`tokio-console runtime diagnostics enabled\`
- Startup log artifact: \`${LOG_PATH}\`

Next manual step:

\`\`\`bash
tokio-console
\`\`\`
EOF

cat "${REPORT_PATH}"

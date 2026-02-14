#!/usr/bin/env bash
set -euo pipefail

FUZZ_TIME_SECONDS="${FUZZ_TIME_SECONDS:-30}"
ARTIFACT_ROOT="${ARTIFACT_ROOT:-ci-artifacts/phase03-fuzz}"
TOOLCHAIN="${TOOLCHAIN:-nightly}"
TARGETS=("packet_parser" "archived_payload_access")

run_cmd() {
  if [[ "${DRY_RUN:-0}" == "1" ]]; then
    echo "$*"
    return 0
  fi
  "$@"
}

mkdir -p "${ARTIFACT_ROOT}/packet_parser" "${ARTIFACT_ROOT}/archived_payload_access"

for target in "${TARGETS[@]}"; do
  run_cmd cargo "+${TOOLCHAIN}" fuzz run "${target}" -- \
    -max_total_time="${FUZZ_TIME_SECONDS}" \
    -artifact_prefix="${ARTIFACT_ROOT}/${target}/"
done

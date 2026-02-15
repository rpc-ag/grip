#!/usr/bin/env bash
set -euo pipefail

BOLERO_ENGINE="${BOLERO_ENGINE:-random}"
BOLERO_RUNS="${BOLERO_RUNS:-256}"
BOLERO_SEED="${BOLERO_SEED:-20260214}"
TOOLCHAIN="${TOOLCHAIN:-nightly}"
ARTIFACT_ROOT="${ARTIFACT_ROOT:-ci-artifacts/phase03-bolero}"
TARGETS=("phase03_bolero_scenarios" "phase03_bolero_state_scenarios")

run_cmd() {
  if [[ "${DRY_RUN:-0}" == "1" ]]; then
    echo "$*"
    return 0
  fi
  "$@"
}

mkdir -p "${ARTIFACT_ROOT}"

for target in "${TARGETS[@]}"; do
  target_root="${ARTIFACT_ROOT}/${target}"
  mkdir -p "${target_root}/corpus" "${target_root}/crashes"

  run_cmd cargo bolero test "${target}" \
    --engine "${BOLERO_ENGINE}" \
    -S "${BOLERO_SEED}" \
    -r "${BOLERO_RUNS}" \
    --toolchain "${TOOLCHAIN}" \
    --corpus-dir "${target_root}/corpus" \
    --crashes-dir "${target_root}/crashes" \
    --timeout 10s \
    --manifest-path Cargo.toml

  run_cmd cargo bolero reduce "${target}" \
    --engine "${BOLERO_ENGINE}" \
    --toolchain "${TOOLCHAIN}" \
    --manifest-path Cargo.toml
done

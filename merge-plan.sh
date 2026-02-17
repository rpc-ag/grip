#!/usr/bin/env bash
set -euo pipefail

PLAN_DIR="${1:-plan}"
OUT_FILE="${2:-plan-merged.md}"

if [[ ! -d "$PLAN_DIR" ]]; then
  echo "Error: directory '$PLAN_DIR' does not exist." >&2
  exit 1
fi

tmp_file="$(mktemp)"
trap 'rm -f "$tmp_file"' EXIT

first=1
while IFS= read -r file; do
  if [[ "$file" == "$OUT_FILE" ]]; then
    continue
  fi

  if [[ $first -eq 0 ]]; then
    printf '%s\n' '--------------------' >> "$tmp_file"
  fi

  printf 'File: %s\n' "$file" >> "$tmp_file"
  cat "$file" >> "$tmp_file"
  printf '\n' >> "$tmp_file"
  first=0
done < <(find "$PLAN_DIR" -type f | sort)

mv "$tmp_file" "$OUT_FILE"
echo "Wrote $OUT_FILE"

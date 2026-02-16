#!/usr/bin/env bash
set -euo pipefail

PHASE03_ALERT_FIRE_DRILL_REPORT_PATH="${PHASE03_ALERT_FIRE_DRILL_REPORT_PATH:-ci-artifacts/phase03-observability/phase03-alert-fire-drill-report.md}"

mkdir -p "$(dirname "${PHASE03_ALERT_FIRE_DRILL_REPORT_PATH}")"

PHASE03_ALERT_FIRE_DRILL_REPORT_PATH="${PHASE03_ALERT_FIRE_DRILL_REPORT_PATH}" \
  cargo test --test phase03_observability_dashboards_alerts --test phase03_alert_fire_drill --test phase03_alert_fire_drill_runner --test phase03_observability_dashboards_alerts_doc -- --test-threads=1

cat "${PHASE03_ALERT_FIRE_DRILL_REPORT_PATH}"

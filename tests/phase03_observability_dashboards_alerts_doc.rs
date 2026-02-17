use std::fs;

#[test]
fn phase03_observability_dashboards_alerts_doc_covers_thresholds_and_fire_drill() {
    let doc = fs::read_to_string("docs/phase03-observability-dashboards-alerts.md")
        .expect("phase03 dashboards and alerts doc should exist");

    assert!(doc.contains("# Phase 03 Dashboards and Alerts"));
    assert!(doc.contains("ops/observability/phase03-dashboards.json"));
    assert!(doc.contains("ops/observability/phase03-alert-rules.json"));
    assert!(doc.contains("ops/observability/fixtures/phase03-alert-fire-drill.json"));
    assert!(doc.contains("scripts/phase03-synthetic-alert-drill.sh"));
    assert!(doc.contains("150ms"));
    assert!(doc.contains("8ms"));
    assert!(doc.contains("30ms"));
    assert!(doc.contains("200ms"));
    assert!(doc.contains("90%"));
    assert!(doc.contains("85%"));
    assert!(doc.contains("phase03_fd_usage_percent"));
    assert!(doc.contains("phase03_fd_threshold_breach"));
    assert!(doc.contains("60s"));
    assert!(doc.contains("phase03-alert-fire-drill-report.md"));
}

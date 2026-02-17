use serde_json::Value;
use std::fs;

#[test]
fn phase03_dashboard_and_alert_assets_cover_latency_and_degradation_thresholds() {
    let dashboards = fs::read_to_string("ops/observability/phase03-dashboards.json")
        .expect("phase03 dashboards asset should exist");
    let alerts = fs::read_to_string("ops/observability/phase03-alert-rules.json")
        .expect("phase03 alert rules asset should exist");

    let dashboards_value: Value =
        serde_json::from_str(&dashboards).expect("dashboard asset should be valid JSON");
    let alerts_value: Value =
        serde_json::from_str(&alerts).expect("alert rules asset should be valid JSON");

    assert_eq!(dashboards_value["schema_version"].as_u64(), Some(1));
    assert_eq!(alerts_value["schema_version"].as_u64(), Some(1));

    let dashboard_text = dashboards_value.to_string();
    assert!(dashboard_text.contains("Stream Open p99 (ms)"));
    assert!(dashboard_text.contains("Frame Decode p99 (ms)"));
    assert!(dashboard_text.contains("Persistence Commit p99 (ms)"));
    assert!(dashboard_text.contains("Replay First-Byte p99 (ms)"));
    assert!(dashboard_text.contains("Queue Saturation (%)"));
    assert!(dashboard_text.contains("Memory Utilization (%)"));
    assert!(dashboard_text.contains("FD Utilization (%)"));
    assert!(dashboard_text.contains("Error Rate by Class"));
    assert!(dashboard_text.contains("Degraded Mode State"));

    let alert_text = alerts_value.to_string();
    assert!(alert_text.contains("phase03_stream_open_p99_latency_breach"));
    assert!(alert_text.contains("phase03_frame_decode_p99_latency_breach"));
    assert!(alert_text.contains("phase03_persistence_commit_p99_latency_breach"));
    assert!(alert_text.contains("phase03_replay_first_byte_p99_latency_breach"));
    assert!(alert_text.contains("phase03_queue_saturation_sustained"));
    assert!(alert_text.contains("phase03_memory_threshold_breach"));
    assert!(alert_text.contains("phase03_fd_threshold_breach"));
    assert!(alert_text.contains("phase03_fd_usage_percent"));
    assert!(alert_text.contains("phase03_degraded_mode_entry"));

    assert!(alert_text.contains("\"threshold\":150.0"));
    assert!(alert_text.contains("\"threshold\":8.0"));
    assert!(alert_text.contains("\"threshold\":30.0"));
    assert!(alert_text.contains("\"threshold\":200.0"));
    assert!(alert_text.contains("\"threshold\":90.0"));
    assert!(alert_text.contains("\"duration_seconds\":30"));
    assert!(alert_text.contains("\"threshold\":85.0"));
    assert!(alert_text.contains("\"duration_seconds\":60"));
}

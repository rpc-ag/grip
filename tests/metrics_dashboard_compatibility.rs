use grip::metrics::runtime_metrics;
use grip::metrics::schema::OBSERVABILITY_SCHEMA_VERSION;

#[test]
fn old_dashboards_keep_working_with_existing_metric_queries() {
    let rendered = runtime_metrics().render_prometheus();
    let legacy_dashboard_metrics = [
        "grip_metrics_exporter_up",
        "grip_transport_quic_connect_total",
        "grip_transport_quic_send_total",
        "grip_transport_quic_recv_total",
        "grip_transport_ws_connect_total",
        "grip_transport_ws_send_total",
        "grip_transport_ws_recv_total",
        "grip_persistence_commit_total",
        "grip_persistence_queue_overflow_total",
        "grip_persistence_replay_started_total",
        "grip_persistence_replay_timeout_total",
        "grip_decode_success_total",
        "grip_decode_error_malformed_total",
        "grip_decode_error_unsupported_version_total",
        "grip_decode_error_limit_exceeded_total",
        "grip_decode_error_internal_total",
    ];

    for metric_name in legacy_dashboard_metrics {
        assert!(
            metric_line_exists(&rendered, metric_name),
            "legacy dashboard query metric must remain present: {metric_name}"
        );
    }
}

#[test]
fn new_dashboards_can_read_observability_schema_version() {
    let rendered = runtime_metrics().render_prometheus();
    let version = metric_value(&rendered, "grip_observability_schema_version")
        .expect("schema version metric should be exported");

    assert_eq!(
        version, OBSERVABILITY_SCHEMA_VERSION,
        "schema version metric should match centralized observability schema version"
    );
}

fn metric_line_exists(metrics: &str, metric_name: &str) -> bool {
    metrics
        .lines()
        .any(|line| line.starts_with(metric_name) && line.split_whitespace().count() == 2)
}

fn metric_value(metrics: &str, metric_name: &str) -> Option<u64> {
    metrics.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        match (parts.next(), parts.next(), parts.next()) {
            (Some(name), Some(value), None) if name == metric_name => value.parse::<u64>().ok(),
            _ => None,
        }
    })
}

use grip::status::{render_live_with_size, render_plain, RecentRequest, StatusSnapshot};
use std::env;
use std::fs;
use std::path::PathBuf;

#[test]
fn phase04_live_operator_status_ux_surfaces_rollout_and_failover_state() {
    let snapshot = failover_snapshot();
    let live = render_live_with_size(&snapshot, 140, 40);

    assert!(live.contains("requests/sec sparkline"));
    assert!(live.contains("last 5 requests"));
    assert!(live.contains("tunnel p99 latency"));
    assert!(live.contains("rollout/failover state"));
    assert!(live.contains("queue saturation: 96%"));
    assert!(live.contains("degraded mode: on (region partition)"));
    assert!(live.contains("routing mode: failover"));
    assert!(live.contains("active region: us-west-2"));
    assert!(live.contains("failover target: us-east-1"));

    let output_path = env_path(
        "PHASE04_LIVE_STATUS_DASHBOARD_PATH",
        "ci-artifacts/phase04-live-status/phase04-live-status-dashboard.txt",
    );
    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent).expect("create live status artifact directory");
    }
    fs::write(&output_path, &live).expect("write live status artifact");

    let persisted = fs::read_to_string(&output_path).expect("read live status artifact");
    assert!(persisted.contains("rollout/failover state"));
    assert!(persisted.contains("degraded mode: on (region partition)"));
}

#[test]
fn phase04_live_operator_status_ux_plain_mode_exposes_degraded_and_failover_fields() {
    let snapshot = failover_snapshot();
    let plain = render_plain(&snapshot);

    assert!(plain.contains("mode=plain"));
    assert!(plain.contains("queue_saturation_percent=96"));
    assert!(plain.contains("degraded_mode=true"));
    assert!(plain.contains("degraded_reason=region partition"));
    assert!(plain.contains("routing_mode=failover"));
    assert!(plain.contains("active_region=us-west-2"));
    assert!(plain.contains("failover_target_region=us-east-1"));
}

fn failover_snapshot() -> StatusSnapshot {
    StatusSnapshot {
        requests_per_sec_history: vec![21, 34, 55, 89, 144],
        last_requests: vec![
            RecentRequest {
                method: "GET".to_string(),
                path: "/healthz".to_string(),
                status: 200,
                latency_ms: 8,
            },
            RecentRequest {
                method: "POST".to_string(),
                path: "/v1/tunnels".to_string(),
                status: 503,
                latency_ms: 85,
            },
            RecentRequest {
                method: "GET".to_string(),
                path: "/v1/status".to_string(),
                status: 200,
                latency_ms: 12,
            },
        ],
        tunnel_p99_latency_ms: 185,
        queue_saturation_percent: 96,
        degraded_mode: true,
        degraded_reason: "region partition".to_string(),
        routing_mode: "failover".to_string(),
        active_region: "us-west-2".to_string(),
        failover_target_region: Some("us-east-1".to_string()),
    }
}

fn env_path(name: &str, default: &str) -> PathBuf {
    env::var(name)
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(default))
}

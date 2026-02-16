use assert_cmd::Command;
use predicates::str::contains;

fn grip_cmd() -> Command {
    Command::new(assert_cmd::cargo::cargo_bin!("grip"))
}

#[test]
fn status_plain_mode_is_default_and_machine_readable() {
    grip_cmd()
        .arg("status")
        .assert()
        .success()
        .stdout(contains("mode=plain"))
        .stdout(contains("requests_per_sec_current="))
        .stdout(contains("tunnel_p99_latency_ms="))
        .stdout(contains("queue_saturation_percent="))
        .stdout(contains("degraded_mode="))
        .stdout(contains("routing_mode="))
        .stdout(contains("recent_requests="));
}

#[test]
fn status_live_mode_renders_required_ratatui_widgets() {
    grip_cmd()
        .args(["status", "--live"])
        .assert()
        .success()
        .stdout(contains("requests/sec sparkline"))
        .stdout(contains("last 5 requests"))
        .stdout(contains("tunnel p99 latency"))
        .stdout(contains("rollout/failover state"));
}

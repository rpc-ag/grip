use std::fs;

#[test]
fn phase04_live_operator_status_ux_doc_covers_live_confidence_and_rollout_failover_fields() {
    let doc = fs::read_to_string("docs/phase04-live-operator-status-ux.md")
        .expect("phase04 live operator status UX doc should exist");

    assert!(doc.contains("# Phase 04 Live Operator Status UX"));
    assert!(doc.contains("ratatui"));
    assert!(doc.contains("rollout/failover state"));
    assert!(doc.contains("queue saturation"));
    assert!(doc.contains("degraded mode"));
    assert!(doc.contains("routing mode"));
    assert!(doc.contains("active region"));
    assert!(doc.contains("failover target"));
    assert!(doc.contains("src/status/mod.rs"));
    assert!(doc.contains("scripts/phase04-live-operator-status-ux-check.sh"));
    assert!(doc.contains("phase04-live-status-dashboard.txt"));
    assert!(doc.contains(
        "cargo test --test phase04_live_operator_status_ux --test phase04_live_operator_status_ux_runner --test phase04_live_operator_status_ux_doc -- --test-threads=1"
    ));
    assert!(doc.contains("bash scripts/phase04-live-operator-status-ux-check.sh"));
}

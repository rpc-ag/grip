use std::fs;

#[test]
fn operator_degraded_mode_runbook_covers_ws_fallback_emfile_and_staged_drill() {
    let runbook = fs::read_to_string("docs/operator-degraded-mode-runbook.md")
        .expect("operator degraded-mode runbook should exist");

    assert!(runbook.contains("# Operator Degraded-Mode Runbook (Phase 02)"));
    assert!(runbook.contains("WS fallback active"));
    assert!(runbook.contains("after two consecutive QUIC connect failures within 60 seconds"));
    assert!(runbook.contains("every 5 minutes"));
    assert!(runbook.contains("EMFILE"));
    assert!(runbook.contains("errno `24`"));
    assert!(runbook.contains("ulimit -n"));
    assert!(runbook.contains("lsof -p <grip-edge-pid> | wc -l"));

    assert!(runbook.contains("## Staged Incident Drill Record"));
    assert!(runbook.contains("Drill date: `2026-02-13`"));
    assert!(runbook.contains("cargo test --test packet_loss_chaos --test reconnect_storm_multi_client -- --test-threads=1"));
    assert!(runbook.contains("cargo test --test overload_response_mapping -- --test-threads=1"));
    assert!(runbook.contains("Result: pass"));
}

#[test]
fn operator_runbook_links_degraded_mode_runbook() {
    let runbook = fs::read_to_string("docs/operator-runbook.md")
        .expect("operator runbook should exist");

    assert!(runbook.contains("docs/operator-degraded-mode-runbook.md"));
}

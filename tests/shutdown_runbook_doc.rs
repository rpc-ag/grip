use std::fs;

#[test]
fn shutdown_runbook_documents_graceful_and_forced_stop_with_staging_dry_run() {
    let runbook =
        fs::read_to_string("docs/shutdown-runbook.md").expect("shutdown runbook should exist");

    assert!(runbook.contains("# Shutdown Runbook (Phase 01)"));
    assert!(runbook.contains("## Graceful Stop Procedure"));
    assert!(runbook.contains("## Forced Stop Procedure (Timeout Escalation)"));

    assert!(runbook.contains("default shutdown grace period is `5s`"));
    assert!(runbook.contains("ShutdownMode::Graceful"));
    assert!(runbook.contains("ShutdownMode::ForcedTimeout"));
    assert!(runbook.contains("RuntimeError::ShutdownTimeout"));
    assert!(runbook.contains("grip::runtime::shutdown_timeout"));

    assert!(runbook.contains("requested_workers = 4"));
    assert!(runbook.contains("stopped_workers = 4"));
    assert!(runbook.contains("timed_out_workers = []"));
    assert!(runbook.contains("## Shutdown State Diagram"));
    assert!(runbook.contains("stateDiagram-v2"));
    assert!(runbook.contains("Running --> DrainRequested"));
    assert!(runbook.contains("Draining --> GracefulStopped"));
    assert!(runbook.contains("Draining --> ForcedTimeout"));
    assert!(runbook.contains("ForcedTimeout --> ForceKill"));

    assert!(runbook.contains("## Staging Dry-Run Record"));
    assert!(runbook.contains("Dry-run date: `2026-02-13`"));
    assert!(runbook.contains("cargo test --test shutdown_coordinator -- --test-threads=1"));
    assert!(runbook.contains("Result: pass"));
}

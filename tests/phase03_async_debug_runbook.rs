use grip::runtime::async_debug::TOKIO_CONSOLE_OPT_IN_ENV_VAR;
use std::fs;

#[test]
fn phase03_async_debug_runbook_covers_tokio_console_workflow_and_onboarding_dry_run() {
    let runbook = fs::read_to_string("docs/phase03-async-debug-runbook.md")
        .expect("phase03 async-debug runbook should exist");

    assert!(runbook.contains("# Phase 03 Async-Debug Runbook (`tokio-console`)"));
    assert!(runbook.contains("cargo install tokio-console"));
    assert!(runbook.contains("RUSTFLAGS=\"--cfg tokio_unstable\""));
    assert!(runbook.contains("GRIP_PROFILE=debug"));
    assert!(runbook.contains("cargo run --bin grip-edge"));
    assert!(runbook.contains(TOKIO_CONSOLE_OPT_IN_ENV_VAR));
    assert!(runbook.contains("tokio-console runtime diagnostics enabled"));
    assert!(runbook.contains("edge_http_server"));
    assert!(runbook.contains("scripts/phase03-async-debug-onboarding-dry-run.sh"));
    assert!(runbook.contains("phase03-async-debug-onboarding-report.md"));
}

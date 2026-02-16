use std::fs;

#[test]
fn phase03_async_debug_onboarding_dry_run_script_validates_console_startup_signal() {
    let script = fs::read_to_string("scripts/phase03-async-debug-onboarding-dry-run.sh")
        .expect("phase03 async-debug onboarding dry run script should exist");

    assert!(script.contains("GRIP_PHASE03_ASYNC_DEBUG_STARTUP_TIMEOUT_SECONDS"));
    assert!(script.contains("cargo test --test phase03_async_debug_runbook --test phase03_async_debug_onboarding_dry_run_runner -- --test-threads=1"));
    assert!(script.contains("RUSTFLAGS=\"--cfg tokio_unstable\""));
    assert!(script.contains("GRIP_PROFILE=debug"));
    assert!(script.contains("GRIP_EDGE_LISTEN_ADDR=127.0.0.1:0"));
    assert!(script.contains("cargo run --bin grip-edge"));
    assert!(script.contains("tokio-console runtime diagnostics enabled"));
    assert!(script.contains("phase03-async-debug-onboarding-report.md"));
}

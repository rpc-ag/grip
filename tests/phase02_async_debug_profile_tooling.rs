use grip::profile::Profile;
use grip::runtime::async_debug::{
    resolve_async_debug_console_config, AsyncDebugConsoleSource, TOKIO_CONSOLE_OPT_IN_ENV_VAR,
};
use std::fs;

#[test]
fn phase02_async_debug_wiring_keeps_console_subscriber_profile_and_env_controls() {
    let debug_profile = resolve_async_debug_console_config(Profile::Debug, None);
    assert!(debug_profile.enabled);
    assert_eq!(
        debug_profile.source,
        Some(AsyncDebugConsoleSource::DebugProfile)
    );

    let chaos_opt_in = resolve_async_debug_console_config(Profile::Chaos, Some("1"));
    assert!(chaos_opt_in.enabled);
    assert_eq!(chaos_opt_in.source, Some(AsyncDebugConsoleSource::EnvOptIn));

    let chaos_default = resolve_async_debug_console_config(Profile::Chaos, None);
    assert!(!chaos_default.enabled);
    assert_eq!(chaos_default.source, None);

    let async_debug_source =
        fs::read_to_string("src/runtime/async_debug.rs").expect("async debug source should exist");
    assert!(async_debug_source.contains("console_subscriber::init();"));

    let smoke_bin_source = fs::read_to_string("src/bin/phase02-async-debug-smoke.rs")
        .expect("phase02 async-debug smoke binary should exist");
    assert!(smoke_bin_source.contains("init_async_debug_console"));
    assert!(smoke_bin_source.contains("PersistenceWriteHandle::start"));
    assert!(smoke_bin_source.contains("persistence_replay_stream"));
}

#[test]
fn phase02_async_debug_runbook_covers_tokio_console_transport_persistence_workflow() {
    let runbook = fs::read_to_string("docs/phase02-async-debug-runbook.md")
        .expect("phase02 async-debug runbook should exist");

    assert!(runbook.contains("# Phase 02 Async-Debug Runbook (`tokio-console`)"));
    assert!(runbook.contains("cargo install tokio-console"));
    assert!(runbook.contains("RUSTFLAGS=\"--cfg tokio_unstable\""));
    assert!(runbook.contains("cargo run --bin phase02-async-debug-smoke"));
    assert!(runbook.contains("GRIP_PROFILE=debug"));
    assert!(runbook.contains(TOKIO_CONSOLE_OPT_IN_ENV_VAR));
    assert!(runbook.contains("GRIP_PHASE02_ASYNC_DEBUG_SECONDS"));
    assert!(runbook.contains("persistence_write_actor"));
    assert!(runbook.contains("persistence_replay_stream"));
    assert!(runbook.contains("task_name"));
    assert!(runbook.contains("parent_id"));
    assert!(runbook.contains("console-subscriber"));
}

use grip::profile::Profile;
use grip::runtime::async_debug::{
    resolve_async_debug_console_config, AsyncDebugConsoleSource, TOKIO_CONSOLE_OPT_IN_ENV_VAR,
};
use std::fs;

#[test]
fn async_debug_console_enablement_matches_profile_and_opt_in_contract() {
    let debug_profile = resolve_async_debug_console_config(Profile::Debug, None);
    assert!(debug_profile.enabled);
    assert_eq!(
        debug_profile.source,
        Some(AsyncDebugConsoleSource::DebugProfile)
    );

    let env_opt_in = resolve_async_debug_console_config(Profile::Production, Some("1"));
    assert!(env_opt_in.enabled);
    assert_eq!(env_opt_in.source, Some(AsyncDebugConsoleSource::EnvOptIn));

    let default_disabled = resolve_async_debug_console_config(Profile::Production, None);
    assert!(!default_disabled.enabled);
    assert_eq!(default_disabled.source, None);
}

#[test]
fn async_debug_runbook_covers_tokio_console_workflow() {
    let runbook = fs::read_to_string("docs/async-debug-profile-runbook.md")
        .expect("async-debug runbook should exist");

    assert!(runbook.contains("# Async Debug Profile Runbook (`tokio-console`)"));
    assert!(runbook.contains("cargo install tokio-console"));
    assert!(runbook.contains("RUSTFLAGS=\"--cfg tokio_unstable\""));
    assert!(runbook.contains("GRIP_PROFILE=debug cargo run --bin grip-edge"));
    assert!(runbook.contains(TOKIO_CONSOLE_OPT_IN_ENV_VAR));
    assert!(runbook.contains("tokio-console"));
    assert!(runbook.contains("edge_http_server"));
}

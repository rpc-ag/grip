use grip::profile::Profile;
use grip::runtime::async_debug::AsyncDebugConsoleSource;
use grip::runtime::observability::{
    default_tokio_console_endpoint, observability_profile_split_matrix,
    render_observability_profile_split_markdown, TracingLogFormat, TracingSubscriberConfig,
};
use std::env;
use std::fs;
use std::path::PathBuf;

#[test]
fn phase04_observability_profile_split_preserves_production_json_and_local_pretty_defaults() {
    let matrix = observability_profile_split_matrix(None);
    assert_eq!(matrix.len(), 4);

    let production = config_for(&matrix, Profile::Production);
    assert_eq!(production.format, TracingLogFormat::Json);
    assert!(!production.console_enabled);
    assert_eq!(production.console_source, None);
    assert_eq!(production.console_endpoint, None);

    let debug = config_for(&matrix, Profile::Debug);
    assert_eq!(debug.format, TracingLogFormat::Pretty);
    assert!(debug.console_enabled);
    assert_eq!(
        debug.console_source,
        Some(AsyncDebugConsoleSource::DebugProfile)
    );
    assert_eq!(
        debug.console_endpoint,
        Some(default_tokio_console_endpoint())
    );

    for profile in [Profile::Chaos, Profile::Introspection] {
        let config = config_for(&matrix, profile);
        assert_eq!(config.format, TracingLogFormat::Pretty);
        assert!(!config.console_enabled);
        assert_eq!(config.console_source, None);
        assert_eq!(config.console_endpoint, None);
    }

    let report = render_observability_profile_split_markdown(&matrix, None);
    let report_path = env_path(
        "PHASE04_OBSERVABILITY_PROFILE_REPORT_PATH",
        "ci-artifacts/phase04-observability/phase04-observability-profile-split.md",
    );
    if let Some(parent) = report_path.parent() {
        fs::create_dir_all(parent).expect("create observability report directory");
    }
    fs::write(&report_path, report).expect("write observability report");

    let report_contents = fs::read_to_string(&report_path).expect("read observability report");
    assert!(report_contents.contains("# Phase 04 Observability Profile Split Report"));
    assert!(report_contents.contains("console opt-in input: `<unset>`"));
    assert!(report_contents.contains("| production | json | false | none | none |"));
    assert!(report_contents.contains("| debug | pretty | true | debug-profile |"));
    assert!(report_contents.contains("| chaos | pretty | false | none | none |"));
    assert!(report_contents.contains("| introspection | pretty | false | none | none |"));
}

#[test]
fn phase04_observability_profile_split_allows_runtime_console_opt_in_without_changing_formats() {
    let matrix = observability_profile_split_matrix(Some("true"));

    let production = config_for(&matrix, Profile::Production);
    assert_eq!(production.format, TracingLogFormat::Json);
    assert!(production.console_enabled);
    assert_eq!(
        production.console_source,
        Some(AsyncDebugConsoleSource::EnvOptIn)
    );
    assert_eq!(
        production.console_endpoint,
        Some(default_tokio_console_endpoint())
    );

    let debug = config_for(&matrix, Profile::Debug);
    assert_eq!(debug.format, TracingLogFormat::Pretty);
    assert!(debug.console_enabled);
    assert_eq!(
        debug.console_source,
        Some(AsyncDebugConsoleSource::DebugProfile)
    );

    for profile in [Profile::Chaos, Profile::Introspection] {
        let config = config_for(&matrix, profile);
        assert_eq!(config.format, TracingLogFormat::Pretty);
        assert!(config.console_enabled);
        assert_eq!(
            config.console_source,
            Some(AsyncDebugConsoleSource::EnvOptIn)
        );
        assert_eq!(
            config.console_endpoint,
            Some(default_tokio_console_endpoint())
        );
    }
}

#[test]
fn phase04_observability_profile_split_keeps_console_disabled_for_non_truthy_opt_in() {
    let matrix = observability_profile_split_matrix(Some("0"));

    let production = config_for(&matrix, Profile::Production);
    assert_eq!(production.format, TracingLogFormat::Json);
    assert!(!production.console_enabled);
    assert_eq!(production.console_source, None);

    let debug = config_for(&matrix, Profile::Debug);
    assert_eq!(debug.format, TracingLogFormat::Pretty);
    assert!(debug.console_enabled);
    assert_eq!(
        debug.console_source,
        Some(AsyncDebugConsoleSource::DebugProfile)
    );

    for profile in [Profile::Chaos, Profile::Introspection] {
        let config = config_for(&matrix, profile);
        assert_eq!(config.format, TracingLogFormat::Pretty);
        assert!(!config.console_enabled);
        assert_eq!(config.console_source, None);
    }
}

fn config_for(matrix: &[TracingSubscriberConfig], profile: Profile) -> &TracingSubscriberConfig {
    matrix
        .iter()
        .find(|config| config.profile == profile)
        .unwrap_or_else(|| panic!("missing observability config for {}", profile.as_str()))
}

fn env_path(name: &str, default: &str) -> PathBuf {
    env::var(name)
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(default))
}

use grip::profile::Profile;
use grip::runtime::async_debug::AsyncDebugConsoleSource;
use grip::runtime::observability::{
    resolve_tracing_subscriber_config, TracingLogFormat, TracingSubscriberConfig,
};

#[test]
fn production_profile_uses_json_layers_without_console_by_default() {
    let config = resolve_tracing_subscriber_config(Profile::Production, None);

    assert_eq!(config.format, TracingLogFormat::Json);
    assert!(!config.console_enabled);
    assert_eq!(config.console_source, None);
    assert_eq!(config.layer_names(), vec!["env_filter", "fmt_json"]);
}

#[test]
fn local_profiles_use_pretty_format_without_console_by_default() {
    for profile in [Profile::Chaos, Profile::Introspection] {
        let config = resolve_tracing_subscriber_config(profile, None);

        assert_eq!(config.format, TracingLogFormat::Pretty);
        assert!(!config.console_enabled);
        assert_eq!(config.console_source, None);
        assert_eq!(config.layer_names(), vec!["env_filter", "fmt_pretty"]);
    }
}

#[test]
fn debug_profile_enables_console_layer_with_pretty_format() {
    let config = resolve_tracing_subscriber_config(Profile::Debug, None);
    assert_pretty_console_config(config, AsyncDebugConsoleSource::DebugProfile);
}

#[test]
fn explicit_console_opt_in_enables_console_layer_for_non_debug_profiles() {
    let config = resolve_tracing_subscriber_config(Profile::Production, Some("1"));
    assert_eq!(config.format, TracingLogFormat::Json);
    assert!(config.console_enabled);
    assert_eq!(
        config.console_source,
        Some(AsyncDebugConsoleSource::EnvOptIn)
    );
    assert_eq!(
        config.layer_names(),
        vec!["env_filter", "fmt_json", "console_subscriber"]
    );
}

fn assert_pretty_console_config(
    config: TracingSubscriberConfig,
    expected_source: AsyncDebugConsoleSource,
) {
    assert_eq!(config.format, TracingLogFormat::Pretty);
    assert!(config.console_enabled);
    assert_eq!(config.console_source, Some(expected_source));
    assert_eq!(
        config.layer_names(),
        vec!["env_filter", "fmt_pretty", "console_subscriber"]
    );
}

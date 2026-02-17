use grip::profile::Profile;
use grip::runtime::async_debug::AsyncDebugConsoleSource;
use grip::runtime::observability::{
    default_tokio_console_endpoint, emit_structured_log_event, resolve_tracing_subscriber_config,
    StructuredLogContext, TracingLogFormat, TracingSubscriberConfig, REDACTED_SENSITIVE_VALUE,
};
use std::io;
use std::sync::{Arc, Mutex};
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::prelude::*;

#[test]
fn production_profile_uses_json_layers_without_console_by_default() {
    let config = resolve_tracing_subscriber_config(Profile::Production, None);

    assert_eq!(config.format, TracingLogFormat::Json);
    assert!(!config.console_enabled);
    assert_eq!(config.console_source, None);
    assert_eq!(config.console_endpoint, None);
    assert_eq!(config.layer_names(), vec!["env_filter", "fmt_json"]);
}

#[test]
fn local_profiles_use_pretty_format_without_console_by_default() {
    for profile in [Profile::Chaos, Profile::Introspection] {
        let config = resolve_tracing_subscriber_config(profile, None);

        assert_eq!(config.format, TracingLogFormat::Pretty);
        assert!(!config.console_enabled);
        assert_eq!(config.console_source, None);
        assert_eq!(config.console_endpoint, None);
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
    assert_eq!(
        config.console_endpoint,
        Some(default_tokio_console_endpoint())
    );
}

#[test]
fn production_profile_formats_logs_as_json_output() {
    let output = render_json_log_line();
    let line = output
        .lines()
        .find(|candidate| !candidate.trim().is_empty())
        .expect("json tracing output should include a line");
    let value: serde_json::Value =
        serde_json::from_str(line).expect("json profile output should be valid JSON");

    assert_eq!(
        value["level"],
        serde_json::Value::String("INFO".to_string())
    );
    assert_eq!(
        value["fields"]["message"],
        serde_json::Value::String("tracing profile output check".to_string())
    );
    assert_eq!(
        value["fields"]["task_name"],
        serde_json::Value::String("trace_profile_test".to_string())
    );
}

#[test]
fn production_profile_structured_event_contains_correlation_fields_and_redacted_sensitive_value() {
    let output = render_structured_log_line();
    let line = output
        .lines()
        .find(|candidate| !candidate.trim().is_empty())
        .expect("json tracing output should include a line");
    let value: serde_json::Value =
        serde_json::from_str(line).expect("json profile output should be valid JSON");

    assert_eq!(
        value["fields"]["event_name"],
        serde_json::Value::String("edge.startup".to_string())
    );
    assert_eq!(
        value["fields"]["request_id"],
        serde_json::Value::String("req-structured-1".to_string())
    );
    assert_eq!(
        value["fields"]["session_id"],
        serde_json::Value::String("session-1".to_string())
    );
    assert_eq!(value["fields"]["stream_id"], serde_json::Value::from(7_u64));
    assert_eq!(
        value["fields"]["peer"],
        serde_json::Value::String("127.0.0.1:8787".to_string())
    );
    assert_eq!(
        value["fields"]["parent_id"],
        serde_json::Value::String("root".to_string())
    );
    assert_eq!(
        value["fields"]["sensitive"],
        serde_json::Value::String(REDACTED_SENSITIVE_VALUE.to_string())
    );
    assert!(
        !line.contains("dev-token-visible-value"),
        "sensitive source value must be redacted from structured JSON output: {line}"
    );
}

#[test]
fn local_profile_formats_logs_as_pretty_output() {
    let output = render_pretty_log_line();
    assert!(
        output.contains("INFO"),
        "pretty output should include the level: {output}"
    );
    assert!(
        output.contains("tracing profile output check"),
        "pretty output should include the message: {output}"
    );
    assert!(
        output.contains("task_name"),
        "pretty output should include structured fields: {output}"
    );
}

#[test]
fn debug_profile_exposes_default_console_endpoint() {
    let config = resolve_tracing_subscriber_config(Profile::Debug, None);
    assert_eq!(
        config.console_endpoint,
        Some(default_tokio_console_endpoint())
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
        config.console_endpoint,
        Some(default_tokio_console_endpoint())
    );
    assert_eq!(
        config.layer_names(),
        vec!["env_filter", "fmt_pretty", "console_subscriber"]
    );
}

fn render_json_log_line() -> String {
    let writer = SharedWriter::default();
    let subscriber = tracing_subscriber::registry().with(
        tracing_subscriber::fmt::layer()
            .json()
            .without_time()
            .with_ansi(false)
            .with_writer(writer.clone()),
    );

    tracing::subscriber::with_default(subscriber, || {
        tracing::info!(
            task_name = "trace_profile_test",
            "tracing profile output check"
        );
    });

    writer.contents()
}

fn render_structured_log_line() -> String {
    let writer = SharedWriter::default();
    let subscriber = tracing_subscriber::registry().with(
        tracing_subscriber::fmt::layer()
            .json()
            .without_time()
            .with_ansi(false)
            .with_writer(writer.clone()),
    );

    tracing::subscriber::with_default(subscriber, || {
        let context = StructuredLogContext::try_new(
            "req-structured-1",
            "session-1",
            7,
            "127.0.0.1:8787",
            "root",
        )
        .expect("context should be valid");
        emit_structured_log_event("edge.startup", context, Some("dev-token-visible-value"));
    });

    writer.contents()
}

fn render_pretty_log_line() -> String {
    let writer = SharedWriter::default();
    let subscriber = tracing_subscriber::registry().with(
        tracing_subscriber::fmt::layer()
            .pretty()
            .without_time()
            .with_ansi(false)
            .with_writer(writer.clone()),
    );

    tracing::subscriber::with_default(subscriber, || {
        tracing::info!(
            task_name = "trace_profile_test",
            "tracing profile output check"
        );
    });

    writer.contents()
}

#[derive(Clone, Default)]
struct SharedWriter {
    buffer: Arc<Mutex<Vec<u8>>>,
}

impl SharedWriter {
    fn contents(&self) -> String {
        let bytes = self.buffer.lock().expect("writer lock poisoned").clone();
        String::from_utf8(bytes).expect("tracing output should be UTF-8")
    }
}

impl<'a> MakeWriter<'a> for SharedWriter {
    type Writer = SharedWriterGuard;

    fn make_writer(&'a self) -> Self::Writer {
        SharedWriterGuard {
            buffer: Arc::clone(&self.buffer),
        }
    }
}

struct SharedWriterGuard {
    buffer: Arc<Mutex<Vec<u8>>>,
}

impl io::Write for SharedWriterGuard {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.buffer
            .lock()
            .expect("writer lock poisoned")
            .extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

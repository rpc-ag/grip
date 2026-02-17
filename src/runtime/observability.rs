use crate::profile::Profile;
use crate::runtime::async_debug::{
    resolve_async_debug_console_config, AsyncDebugConsoleSource, TOKIO_CONSOLE_OPT_IN_ENV_VAR,
};
use std::fmt::Write as _;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use thiserror::Error;
use tracing_subscriber::prelude::*;
use tracing_subscriber::{fmt, EnvFilter};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TracingLogFormat {
    Json,
    Pretty,
}

pub const TOKIO_CONSOLE_DEFAULT_PORT: u16 = 6669;
pub const OBSERVABILITY_PROFILE_SPLIT_ORDER: [Profile; 4] = [
    Profile::Production,
    Profile::Debug,
    Profile::Chaos,
    Profile::Introspection,
];
pub const REDACTED_SENSITIVE_VALUE: &str = "[REDACTED]";
pub const EMPTY_SENSITIVE_VALUE: &str = "<empty>";

pub fn default_tokio_console_endpoint() -> SocketAddr {
    SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), TOKIO_CONSOLE_DEFAULT_PORT)
}

impl TracingLogFormat {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Json => "json",
            Self::Pretty => "pretty",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StructuredLogContext<'a> {
    request_id: &'a str,
    session_id: &'a str,
    stream_id: u64,
    peer: &'a str,
    parent_id: &'a str,
}

impl<'a> StructuredLogContext<'a> {
    pub fn try_new(
        request_id: &'a str,
        session_id: &'a str,
        stream_id: u64,
        peer: &'a str,
        parent_id: &'a str,
    ) -> Result<Self, StructuredLogContextError> {
        let request_id = require_non_empty(request_id, StructuredLogContextError::EmptyRequestId)?;
        let session_id = require_non_empty(session_id, StructuredLogContextError::EmptySessionId)?;
        let peer = require_non_empty(peer, StructuredLogContextError::EmptyPeer)?;
        let parent_id = require_non_empty(parent_id, StructuredLogContextError::EmptyParentId)?;

        Ok(Self {
            request_id,
            session_id,
            stream_id,
            peer,
            parent_id,
        })
    }

    pub fn request_id(self) -> &'a str {
        self.request_id
    }

    pub fn session_id(self) -> &'a str {
        self.session_id
    }

    pub fn stream_id(self) -> u64 {
        self.stream_id
    }

    pub fn peer(self) -> &'a str {
        self.peer
    }

    pub fn parent_id(self) -> &'a str {
        self.parent_id
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum StructuredLogContextError {
    #[error("request_id must be non-empty")]
    EmptyRequestId,
    #[error("session_id must be non-empty")]
    EmptySessionId,
    #[error("peer must be non-empty")]
    EmptyPeer,
    #[error("parent_id must be non-empty")]
    EmptyParentId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RedactedValue<'a> {
    value: Option<&'a str>,
}

impl<'a> RedactedValue<'a> {
    pub fn new(value: Option<&'a str>) -> Self {
        Self { value }
    }
}

impl std::fmt::Display for RedactedValue<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.value.map(str::trim).filter(|value| !value.is_empty()) {
            Some(_) => f.write_str(REDACTED_SENSITIVE_VALUE),
            None => f.write_str(EMPTY_SENSITIVE_VALUE),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TracingSubscriberConfig {
    pub profile: Profile,
    pub format: TracingLogFormat,
    pub console_enabled: bool,
    pub console_source: Option<AsyncDebugConsoleSource>,
    pub console_endpoint: Option<SocketAddr>,
}

impl TracingSubscriberConfig {
    pub fn layer_names(&self) -> Vec<&'static str> {
        let mut layers = vec!["env_filter"];
        match self.format {
            TracingLogFormat::Json => layers.push("fmt_json"),
            TracingLogFormat::Pretty => layers.push("fmt_pretty"),
        }
        if self.console_enabled {
            layers.push("console_subscriber");
        }
        layers
    }
}

pub fn resolve_tracing_subscriber_config(
    profile: Profile,
    console_opt_in_env: Option<&str>,
) -> TracingSubscriberConfig {
    let format = if profile == Profile::Production {
        TracingLogFormat::Json
    } else {
        TracingLogFormat::Pretty
    };

    let async_debug = resolve_async_debug_console_config(profile, console_opt_in_env);
    let console_endpoint = async_debug.enabled.then(default_tokio_console_endpoint);
    TracingSubscriberConfig {
        profile,
        format,
        console_enabled: async_debug.enabled,
        console_source: async_debug.source,
        console_endpoint,
    }
}

pub fn observability_profile_split_matrix(
    console_opt_in_env: Option<&str>,
) -> Vec<TracingSubscriberConfig> {
    OBSERVABILITY_PROFILE_SPLIT_ORDER
        .iter()
        .map(|profile| resolve_tracing_subscriber_config(*profile, console_opt_in_env))
        .collect()
}

pub fn render_observability_profile_split_markdown(
    matrix: &[TracingSubscriberConfig],
    console_opt_in_env: Option<&str>,
) -> String {
    let mut markdown = String::new();
    let _ = writeln!(markdown, "# Phase 04 Observability Profile Split Report");
    let _ = writeln!(markdown);
    let _ = writeln!(
        markdown,
        "console opt-in input: `{}`",
        console_opt_in_env.unwrap_or("<unset>")
    );
    let _ = writeln!(markdown);
    let _ = writeln!(
        markdown,
        "| profile | format | console_enabled | console_source | console_endpoint | layers |"
    );
    let _ = writeln!(markdown, "| --- | --- | --- | --- | --- | --- |");

    for config in matrix {
        let source = config
            .console_source
            .map(AsyncDebugConsoleSource::as_str)
            .unwrap_or("none");
        let endpoint = config
            .console_endpoint
            .map(|value| value.to_string())
            .unwrap_or_else(|| "none".to_string());
        let layers = config.layer_names().join(", ");
        let _ = writeln!(
            markdown,
            "| {} | {} | {} | {} | {} | {} |",
            config.profile.as_str(),
            config.format.as_str(),
            config.console_enabled,
            source,
            endpoint,
            layers
        );
    }

    markdown
}

pub fn emit_structured_log_event(
    event_name: &'static str,
    context: StructuredLogContext<'_>,
    sensitive_value: Option<&str>,
) {
    tracing::info!(
        event_name = event_name,
        request_id = context.request_id(),
        session_id = context.session_id(),
        stream_id = context.stream_id(),
        peer = context.peer(),
        parent_id = context.parent_id(),
        sensitive = %RedactedValue::new(sensitive_value),
        "structured_observability_event"
    );
}

pub fn init_tracing_subscriber(
    profile: Profile,
) -> Result<TracingSubscriberConfig, tracing::subscriber::SetGlobalDefaultError> {
    let console_opt_in_env = std::env::var(TOKIO_CONSOLE_OPT_IN_ENV_VAR).ok();
    let config = resolve_tracing_subscriber_config(profile, console_opt_in_env.as_deref());
    install_tracing_subscriber(&config)?;
    Ok(config)
}

fn install_tracing_subscriber(
    config: &TracingSubscriberConfig,
) -> Result<(), tracing::subscriber::SetGlobalDefaultError> {
    let env_filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));

    if config.console_enabled {
        let console_layer = console_subscriber::ConsoleLayer::builder()
            .server_addr(
                config
                    .console_endpoint
                    .unwrap_or_else(default_tokio_console_endpoint),
            )
            .spawn();
        match config.format {
            TracingLogFormat::Json => {
                let subscriber = tracing_subscriber::registry()
                    .with(env_filter)
                    .with(console_layer)
                    .with(fmt::layer().json());
                tracing::subscriber::set_global_default(subscriber)?;
            }
            TracingLogFormat::Pretty => {
                let subscriber = tracing_subscriber::registry()
                    .with(env_filter)
                    .with(console_layer)
                    .with(fmt::layer().pretty());
                tracing::subscriber::set_global_default(subscriber)?;
            }
        }
        return Ok(());
    }

    match config.format {
        TracingLogFormat::Json => {
            let subscriber = tracing_subscriber::registry()
                .with(env_filter)
                .with(fmt::layer().json());
            tracing::subscriber::set_global_default(subscriber)?;
        }
        TracingLogFormat::Pretty => {
            let subscriber = tracing_subscriber::registry()
                .with(env_filter)
                .with(fmt::layer().pretty());
            tracing::subscriber::set_global_default(subscriber)?;
        }
    }

    Ok(())
}

fn require_non_empty(
    value: &str,
    error: StructuredLogContextError,
) -> Result<&str, StructuredLogContextError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(error);
    }
    Ok(trimmed)
}

#[cfg(test)]
mod tests {
    use super::{
        default_tokio_console_endpoint, emit_structured_log_event,
        observability_profile_split_matrix, render_observability_profile_split_markdown,
        resolve_tracing_subscriber_config, RedactedValue, StructuredLogContext,
        StructuredLogContextError, TracingLogFormat, EMPTY_SENSITIVE_VALUE,
        OBSERVABILITY_PROFILE_SPLIT_ORDER, REDACTED_SENSITIVE_VALUE,
    };
    use crate::profile::Profile;
    use crate::runtime::async_debug::AsyncDebugConsoleSource;
    use std::io;
    use std::sync::{Arc, Mutex};
    use tracing_subscriber::fmt::MakeWriter;
    use tracing_subscriber::prelude::*;

    #[test]
    fn production_profile_defaults_to_json_without_console() {
        let config = resolve_tracing_subscriber_config(Profile::Production, None);
        assert_eq!(config.format, TracingLogFormat::Json);
        assert!(!config.console_enabled);
        assert_eq!(config.console_source, None);
        assert_eq!(config.console_endpoint, None);
        assert_eq!(config.layer_names(), vec!["env_filter", "fmt_json"]);
    }

    #[test]
    fn debug_profile_enables_pretty_and_console() {
        let config = resolve_tracing_subscriber_config(Profile::Debug, None);
        assert_eq!(config.format, TracingLogFormat::Pretty);
        assert!(config.console_enabled);
        assert_eq!(
            config.console_source,
            Some(AsyncDebugConsoleSource::DebugProfile)
        );
        assert_eq!(
            config.console_endpoint,
            Some(default_tokio_console_endpoint())
        );
        assert_eq!(
            config.layer_names(),
            vec!["env_filter", "fmt_pretty", "console_subscriber"]
        );
    }

    #[test]
    fn observability_profile_split_matrix_has_stable_profile_order() {
        let matrix = observability_profile_split_matrix(None);
        let profiles = matrix
            .iter()
            .map(|config| config.profile)
            .collect::<Vec<_>>();
        assert_eq!(profiles, OBSERVABILITY_PROFILE_SPLIT_ORDER.to_vec());
    }

    #[test]
    fn observability_profile_split_report_contains_table_rows() {
        let matrix = observability_profile_split_matrix(None);
        let report = render_observability_profile_split_markdown(&matrix, None);
        assert!(report.contains("# Phase 04 Observability Profile Split Report"));
        assert!(report.contains("| production | json | false | none | none |"));
        assert!(report.contains("| debug | pretty | true | debug-profile |"));
        assert!(report.contains("| chaos | pretty | false | none | none |"));
        assert!(report.contains("| introspection | pretty | false | none | none |"));
    }

    #[test]
    fn structured_log_context_rejects_empty_required_fields() {
        let empty_request = StructuredLogContext::try_new("", "sess-1", 7, "127.0.0.1", "root");
        assert_eq!(
            empty_request.expect_err("request id should be required"),
            StructuredLogContextError::EmptyRequestId
        );

        let empty_session = StructuredLogContext::try_new("req-1", " ", 7, "127.0.0.1", "root");
        assert_eq!(
            empty_session.expect_err("session id should be required"),
            StructuredLogContextError::EmptySessionId
        );

        let empty_peer = StructuredLogContext::try_new("req-1", "sess-1", 7, "", "root");
        assert_eq!(
            empty_peer.expect_err("peer should be required"),
            StructuredLogContextError::EmptyPeer
        );

        let empty_parent = StructuredLogContext::try_new("req-1", "sess-1", 7, "127.0.0.1", "");
        assert_eq!(
            empty_parent.expect_err("parent id should be required"),
            StructuredLogContextError::EmptyParentId
        );
    }

    #[test]
    fn redacted_value_masks_sensitive_fields_deterministically() {
        assert_eq!(
            RedactedValue::new(Some("secret-token-123")).to_string(),
            REDACTED_SENSITIVE_VALUE
        );
        assert_eq!(
            RedactedValue::new(Some("  ")).to_string(),
            EMPTY_SENSITIVE_VALUE
        );
        assert_eq!(RedactedValue::new(None).to_string(), EMPTY_SENSITIVE_VALUE);
    }

    #[test]
    fn structured_log_event_outputs_correlation_fields_and_redacted_sensitive_value() {
        let context = StructuredLogContext::try_new("req-42", "session-7", 11, "127.0.0.1", "root")
            .expect("valid context");
        let writer = SharedWriter::default();
        let subscriber = tracing_subscriber::registry().with(
            tracing_subscriber::fmt::layer()
                .json()
                .without_time()
                .with_ansi(false)
                .with_writer(writer.clone()),
        );

        tracing::subscriber::with_default(subscriber, || {
            emit_structured_log_event("edge.startup", context, Some("dev-token"));
        });

        let line = writer
            .contents()
            .lines()
            .find(|candidate| !candidate.trim().is_empty())
            .expect("json output line should exist")
            .to_string();
        let value: serde_json::Value = serde_json::from_str(&line).expect("output should be json");

        assert_eq!(
            value["fields"]["event_name"],
            serde_json::Value::String("edge.startup".to_string())
        );
        assert_eq!(
            value["fields"]["request_id"],
            serde_json::Value::String("req-42".to_string())
        );
        assert_eq!(
            value["fields"]["session_id"],
            serde_json::Value::String("session-7".to_string())
        );
        assert_eq!(
            value["fields"]["stream_id"],
            serde_json::Value::from(11_u64)
        );
        assert_eq!(
            value["fields"]["peer"],
            serde_json::Value::String("127.0.0.1".to_string())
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
            !line.contains("dev-token"),
            "sensitive source value must not appear in structured log output: {line}"
        );
    }

    #[derive(Clone, Default)]
    struct SharedWriter {
        buffer: Arc<Mutex<Vec<u8>>>,
    }

    impl SharedWriter {
        fn contents(&self) -> String {
            let bytes = self.buffer.lock().expect("writer lock poisoned").clone();
            String::from_utf8(bytes).expect("structured log output should be UTF-8")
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
}

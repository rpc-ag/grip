use crate::profile::Profile;
use crate::runtime::async_debug::{
    resolve_async_debug_console_config, AsyncDebugConsoleSource, TOKIO_CONSOLE_OPT_IN_ENV_VAR,
};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use tracing_subscriber::prelude::*;
use tracing_subscriber::{fmt, EnvFilter};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TracingLogFormat {
    Json,
    Pretty,
}

pub const TOKIO_CONSOLE_DEFAULT_PORT: u16 = 6669;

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

#[cfg(test)]
mod tests {
    use super::{
        default_tokio_console_endpoint, resolve_tracing_subscriber_config, TracingLogFormat,
    };
    use crate::profile::Profile;
    use crate::runtime::async_debug::AsyncDebugConsoleSource;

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
}

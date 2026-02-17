use crate::profile::CONFIG_PATH_ENV_VAR;
use crate::transport::buffer_pool::TransportBufferPoolConfig;
use serde::Deserialize;
use std::env;
use std::path::{Path, PathBuf};
use thiserror::Error;

pub const TRANSPORT_PROFILE_ENV_VAR: &str = "GRIP_TRANSPORT_PROFILE";
const DEFAULT_CONFIG_PATH: &str = "grip.toml";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportProfile {
    Dev,
    Default,
    HighThroughput,
}

impl TransportProfile {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Dev => "dev",
            Self::Default => "default",
            Self::HighThroughput => "high-throughput",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportProfileSource {
    Cli,
    Env,
    Config,
    Default,
}

impl TransportProfileSource {
    fn label(self) -> &'static str {
        match self {
            Self::Cli => "--transport-profile",
            Self::Env => TRANSPORT_PROFILE_ENV_VAR,
            Self::Config => "config file",
            Self::Default => "default",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedTransportProfile {
    pub profile: TransportProfile,
    pub source: TransportProfileSource,
}

#[derive(Debug, Error)]
pub enum TransportProfileConfigError {
    #[error("unknown transport profile `{value}` from {origin}")]
    UnknownProfile { value: String, origin: &'static str },
    #[error("transport profile config file `{0}` was not found")]
    ConfigNotFound(String),
    #[error("failed to read transport profile config file `{0}`")]
    ConfigRead(String, #[source] std::io::Error),
    #[error("failed to parse transport profile config file `{0}`")]
    ConfigParse(String, #[source] toml::de::Error),
}

#[derive(Debug, Deserialize)]
struct TransportProfileConfigFile {
    transport_profile: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransportFlowControlProfile {
    pub max_streams: u32,
    pub send_window_bytes: usize,
    pub recv_window_bytes: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransportProfileSettings {
    pub buffer_pool: TransportBufferPoolConfig,
    pub flow_control: TransportFlowControlProfile,
}

impl TransportProfileSettings {
    pub fn for_profile(profile: TransportProfile) -> Self {
        let (buffer_pool, flow_control) = match profile {
            TransportProfile::Dev => (
                TransportBufferPoolConfig {
                    enabled: true,
                    page_size: 4 * 1024,
                    page_count: 1_024,
                },
                TransportFlowControlProfile {
                    max_streams: 16,
                    send_window_bytes: 128 * 1024,
                    recv_window_bytes: 128 * 1024,
                },
            ),
            TransportProfile::Default => (
                TransportBufferPoolConfig {
                    enabled: true,
                    page_size: 4 * 1024,
                    page_count: 8_192,
                },
                TransportFlowControlProfile {
                    max_streams: 32,
                    send_window_bytes: 256 * 1024,
                    recv_window_bytes: 256 * 1024,
                },
            ),
            TransportProfile::HighThroughput => (
                TransportBufferPoolConfig {
                    enabled: true,
                    page_size: 8 * 1024,
                    page_count: 32_768,
                },
                TransportFlowControlProfile {
                    max_streams: 128,
                    send_window_bytes: 1024 * 1024,
                    recv_window_bytes: 1024 * 1024,
                },
            ),
        };
        Self {
            buffer_pool,
            flow_control,
        }
    }
}

impl Default for TransportProfileSettings {
    fn default() -> Self {
        Self::for_profile(TransportProfile::Default)
    }
}

pub fn resolve_transport_profile(
    cli_profile: Option<&str>,
) -> Result<ResolvedTransportProfile, TransportProfileConfigError> {
    if let Some(cli_value) = cli_profile {
        return parse_transport_profile(cli_value, TransportProfileSource::Cli);
    }

    if let Ok(env_value) = env::var(TRANSPORT_PROFILE_ENV_VAR) {
        return parse_transport_profile(&env_value, TransportProfileSource::Env);
    }

    if let Some(config_value) = load_config_transport_profile()? {
        return parse_transport_profile(&config_value, TransportProfileSource::Config);
    }

    Ok(ResolvedTransportProfile {
        profile: TransportProfile::Default,
        source: TransportProfileSource::Default,
    })
}

pub fn resolve_transport_profile_settings(
    cli_profile: Option<&str>,
) -> Result<TransportProfileSettings, TransportProfileConfigError> {
    let resolved = resolve_transport_profile(cli_profile)?;
    Ok(TransportProfileSettings::for_profile(resolved.profile))
}

pub fn load_transport_profile_settings_from_path(
    config_path: impl AsRef<Path>,
) -> Result<TransportProfileSettings, TransportProfileConfigError> {
    let config_path = config_path.as_ref();
    let path_string = config_path.display().to_string();
    let content = std::fs::read_to_string(config_path)
        .map_err(|source| TransportProfileConfigError::ConfigRead(path_string.clone(), source))?;
    let parsed: TransportProfileConfigFile = toml::from_str(&content)
        .map_err(|source| TransportProfileConfigError::ConfigParse(path_string, source))?;

    match parsed.transport_profile {
        Some(profile) => {
            let resolved = parse_transport_profile(&profile, TransportProfileSource::Config)?;
            Ok(TransportProfileSettings::for_profile(resolved.profile))
        }
        None => Ok(TransportProfileSettings::default()),
    }
}

fn load_config_transport_profile() -> Result<Option<String>, TransportProfileConfigError> {
    let explicit_path = env::var(CONFIG_PATH_ENV_VAR)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());

    let path = explicit_path
        .as_deref()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(DEFAULT_CONFIG_PATH));

    if !path.exists() {
        if explicit_path.is_some() {
            return Err(TransportProfileConfigError::ConfigNotFound(
                path.display().to_string(),
            ));
        }
        return Ok(None);
    }

    let content = std::fs::read_to_string(&path).map_err(|source| {
        TransportProfileConfigError::ConfigRead(path.display().to_string(), source)
    })?;
    let parsed: TransportProfileConfigFile = toml::from_str(&content).map_err(|source| {
        TransportProfileConfigError::ConfigParse(path.display().to_string(), source)
    })?;
    Ok(parsed.transport_profile)
}

fn parse_transport_profile(
    raw_value: &str,
    source: TransportProfileSource,
) -> Result<ResolvedTransportProfile, TransportProfileConfigError> {
    let trimmed = raw_value.trim();
    let normalized = trimmed.to_ascii_lowercase();

    let profile = match normalized.as_str() {
        "dev" => TransportProfile::Dev,
        "default" => TransportProfile::Default,
        "high-throughput" | "high_throughput" => TransportProfile::HighThroughput,
        _ => {
            return Err(TransportProfileConfigError::UnknownProfile {
                value: unknown_value_display(trimmed),
                origin: source.label(),
            })
        }
    };

    Ok(ResolvedTransportProfile { profile, source })
}

fn unknown_value_display(value: &str) -> String {
    if value.is_empty() {
        "<empty>".to_string()
    } else {
        value.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn profile_settings_match_cto_buffer_pool_defaults() {
        let dev = TransportProfileSettings::for_profile(TransportProfile::Dev);
        assert_eq!(dev.buffer_pool.page_size, 4 * 1024);
        assert_eq!(dev.buffer_pool.page_count, 1_024);
        assert_eq!(dev.flow_control.max_streams, 16);
        assert_eq!(dev.flow_control.send_window_bytes, 128 * 1024);
        assert_eq!(dev.flow_control.recv_window_bytes, 128 * 1024);

        let default = TransportProfileSettings::for_profile(TransportProfile::Default);
        assert_eq!(default.buffer_pool.page_size, 4 * 1024);
        assert_eq!(default.buffer_pool.page_count, 8_192);
        assert_eq!(default.flow_control.max_streams, 32);
        assert_eq!(default.flow_control.send_window_bytes, 256 * 1024);
        assert_eq!(default.flow_control.recv_window_bytes, 256 * 1024);

        let high = TransportProfileSettings::for_profile(TransportProfile::HighThroughput);
        assert_eq!(high.buffer_pool.page_size, 8 * 1024);
        assert_eq!(high.buffer_pool.page_count, 32_768);
        assert_eq!(high.flow_control.max_streams, 128);
        assert_eq!(high.flow_control.send_window_bytes, 1024 * 1024);
        assert_eq!(high.flow_control.recv_window_bytes, 1024 * 1024);
    }

    #[test]
    fn transport_profile_parser_accepts_supported_values() {
        let high = parse_transport_profile("high-throughput", TransportProfileSource::Cli)
            .expect("high-throughput should parse");
        assert_eq!(high.profile, TransportProfile::HighThroughput);
        assert_eq!(high.source, TransportProfileSource::Cli);
    }

    #[test]
    fn transport_profile_parser_rejects_unknown_values() {
        let err = parse_transport_profile("oversized", TransportProfileSource::Env)
            .expect_err("unknown profile must fail");
        assert_eq!(
            err.to_string(),
            "unknown transport profile `oversized` from GRIP_TRANSPORT_PROFILE"
        );
    }

    #[test]
    fn load_transport_profile_settings_from_path_reads_profile_field() {
        let path = temp_config_path();
        std::fs::write(&path, "transport_profile = \"dev\"\n")
            .expect("config file should be writable");

        let settings = load_transport_profile_settings_from_path(&path)
            .expect("config profile should map to transport settings");
        assert_eq!(
            settings,
            TransportProfileSettings::for_profile(TransportProfile::Dev)
        );

        let _ = std::fs::remove_file(path);
    }

    fn temp_config_path() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time should be monotonic")
            .as_nanos();
        std::env::temp_dir().join(format!("grip-transport-profile-{nanos}.toml"))
    }
}

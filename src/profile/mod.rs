use miette::Diagnostic;
use serde::Deserialize;
use std::env;
use std::fmt::{self, Display};
use std::fs;
use std::path::PathBuf;
use thiserror::Error;

pub const PROFILE_ENV_VAR: &str = "GRIP_PROFILE";
pub const CONFIG_PATH_ENV_VAR: &str = "GRIP_CONFIG_PATH";
const DEFAULT_CONFIG_PATH: &str = "grip.toml";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    Production,
    Debug,
    Chaos,
    Introspection,
}

impl Profile {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Production => "production",
            Self::Debug => "debug",
            Self::Chaos => "chaos",
            Self::Introspection => "introspection",
        }
    }
}

impl Display for Profile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileSource {
    Cli,
    Env,
    Config,
    Default,
}

impl ProfileSource {
    fn label(self) -> &'static str {
        match self {
            Self::Cli => "--profile",
            Self::Env => PROFILE_ENV_VAR,
            Self::Config => "config file",
            Self::Default => "default",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedProfile {
    pub profile: Profile,
    pub source: ProfileSource,
}

#[derive(Debug, Error, Diagnostic)]
pub enum ProfileError {
    #[error("unknown runtime profile `{0}` from {1}")]
    #[diagnostic(
        code(grip::cli::unknown_profile),
        help(
            "Use one of `production`, `debug`, `chaos`, or `introspection`. Precedence is `--profile` > `GRIP_PROFILE` > config file > `production`."
        )
    )]
    UnknownProfile(String, &'static str),
    #[error("profile config file `{0}` was not found")]
    #[diagnostic(
        code(grip::cli::profile_config_not_found),
        help("Create the file or unset `GRIP_CONFIG_PATH` to use the default profile resolution chain.")
    )]
    ConfigNotFound(String),
    #[error("failed to read profile config file `{0}`")]
    #[diagnostic(
        code(grip::cli::profile_config_read_failed),
        help("Check file permissions and path accessibility, then retry.")
    )]
    ConfigRead(String, #[source] std::io::Error),
    #[error("failed to parse profile config file `{0}`")]
    #[diagnostic(
        code(grip::cli::profile_config_parse_failed),
        help("Use TOML with `profile = \"production|debug|chaos|introspection\"`.")
    )]
    ConfigParse(String, #[source] toml::de::Error),
}

#[derive(Debug, Deserialize)]
struct ProfileConfigFile {
    profile: Option<String>,
}

pub fn resolve_profile(cli_profile: Option<&str>) -> Result<ResolvedProfile, ProfileError> {
    if let Some(cli_value) = cli_profile {
        return parse_profile(cli_value, ProfileSource::Cli);
    }

    if let Ok(env_value) = env::var(PROFILE_ENV_VAR) {
        return parse_profile(&env_value, ProfileSource::Env);
    }

    if let Some(config_value) = load_config_profile()? {
        return parse_profile(&config_value, ProfileSource::Config);
    }

    Ok(ResolvedProfile {
        profile: Profile::Production,
        source: ProfileSource::Default,
    })
}

#[cfg(test)]
fn resolve_from_sources(
    cli_profile: Option<&str>,
    env_profile: Option<&str>,
    config_profile: Option<&str>,
) -> Result<ResolvedProfile, ProfileError> {
    if let Some(cli_value) = cli_profile {
        return parse_profile(cli_value, ProfileSource::Cli);
    }

    if let Some(env_value) = env_profile {
        return parse_profile(env_value, ProfileSource::Env);
    }

    if let Some(config_value) = config_profile {
        return parse_profile(config_value, ProfileSource::Config);
    }

    Ok(ResolvedProfile {
        profile: Profile::Production,
        source: ProfileSource::Default,
    })
}

fn load_config_profile() -> Result<Option<String>, ProfileError> {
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
            return Err(ProfileError::ConfigNotFound(path.display().to_string()));
        }
        return Ok(None);
    }

    let content = fs::read_to_string(&path)
        .map_err(|source| ProfileError::ConfigRead(path.display().to_string(), source))?;

    let parsed: ProfileConfigFile = toml::from_str(&content)
        .map_err(|source| ProfileError::ConfigParse(path.display().to_string(), source))?;

    Ok(parsed.profile)
}

fn parse_profile(raw_value: &str, source: ProfileSource) -> Result<ResolvedProfile, ProfileError> {
    let trimmed = raw_value.trim();
    let normalized = trimmed.to_ascii_lowercase();

    let profile = match normalized.as_str() {
        "production" => Profile::Production,
        "debug" => Profile::Debug,
        "chaos" => Profile::Chaos,
        "introspection" => Profile::Introspection,
        _ => {
            return Err(ProfileError::UnknownProfile(
                unknown_value_display(trimmed),
                source.label(),
            ))
        }
    };

    Ok(ResolvedProfile { profile, source })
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
    use super::{parse_profile, resolve_from_sources, Profile, ProfileSource, ResolvedProfile};

    #[test]
    fn profile_parser_accepts_known_profiles_case_insensitively() {
        let resolved = parse_profile("DeBuG", ProfileSource::Cli).expect("profile should parse");
        assert_eq!(
            resolved,
            ResolvedProfile {
                profile: Profile::Debug,
                source: ProfileSource::Cli
            }
        );
    }

    #[test]
    fn profile_parser_rejects_unknown_profile() {
        let err = parse_profile("staging", ProfileSource::Env).expect_err("profile must fail");
        assert_eq!(
            err.to_string(),
            "unknown runtime profile `staging` from GRIP_PROFILE"
        );
    }

    #[test]
    fn precedence_prefers_cli_over_env_and_config() {
        let resolved = resolve_from_sources(Some("chaos"), Some("debug"), Some("production"))
            .expect("profile should resolve");
        assert_eq!(resolved.profile, Profile::Chaos);
        assert_eq!(resolved.source, ProfileSource::Cli);
    }

    #[test]
    fn precedence_prefers_env_over_config() {
        let resolved = resolve_from_sources(None, Some("introspection"), Some("debug"))
            .expect("profile should resolve");
        assert_eq!(resolved.profile, Profile::Introspection);
        assert_eq!(resolved.source, ProfileSource::Env);
    }

    #[test]
    fn precedence_uses_config_when_cli_and_env_absent() {
        let resolved =
            resolve_from_sources(None, None, Some("debug")).expect("profile should resolve");
        assert_eq!(resolved.profile, Profile::Debug);
        assert_eq!(resolved.source, ProfileSource::Config);
    }

    #[test]
    fn precedence_falls_back_to_production() {
        let resolved = resolve_from_sources(None, None, None).expect("profile should resolve");
        assert_eq!(resolved.profile, Profile::Production);
        assert_eq!(resolved.source, ProfileSource::Default);
    }
}

use crate::profile::Profile;

pub const TOKIO_CONSOLE_OPT_IN_ENV_VAR: &str = "GRIP_ENABLE_TOKIO_CONSOLE";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AsyncDebugConsoleSource {
    DebugProfile,
    EnvOptIn,
}

impl AsyncDebugConsoleSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::DebugProfile => "debug-profile",
            Self::EnvOptIn => "env-opt-in",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AsyncDebugConsoleConfig {
    pub enabled: bool,
    pub source: Option<AsyncDebugConsoleSource>,
}

impl AsyncDebugConsoleConfig {
    fn disabled() -> Self {
        Self {
            enabled: false,
            source: None,
        }
    }

    fn enabled(source: AsyncDebugConsoleSource) -> Self {
        Self {
            enabled: true,
            source: Some(source),
        }
    }
}

pub fn resolve_async_debug_console_config(
    profile: Profile,
    env_opt_in: Option<&str>,
) -> AsyncDebugConsoleConfig {
    if profile == Profile::Debug {
        return AsyncDebugConsoleConfig::enabled(AsyncDebugConsoleSource::DebugProfile);
    }

    if env_opt_in.is_some_and(is_truthy_opt_in) {
        return AsyncDebugConsoleConfig::enabled(AsyncDebugConsoleSource::EnvOptIn);
    }

    AsyncDebugConsoleConfig::disabled()
}

pub fn init_async_debug_console(profile: Profile) -> AsyncDebugConsoleConfig {
    let env_opt_in = std::env::var(TOKIO_CONSOLE_OPT_IN_ENV_VAR).ok();
    let config = resolve_async_debug_console_config(profile, env_opt_in.as_deref());

    if config.enabled {
        console_subscriber::init();
    }

    config
}

fn is_truthy_opt_in(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "yes" | "on"
    )
}

#[cfg(test)]
mod tests {
    use super::{
        resolve_async_debug_console_config, AsyncDebugConsoleSource, TOKIO_CONSOLE_OPT_IN_ENV_VAR,
    };
    use crate::profile::Profile;

    #[test]
    fn debug_profile_enables_tokio_console_without_opt_in() {
        let config = resolve_async_debug_console_config(Profile::Debug, None);
        assert!(config.enabled);
        assert_eq!(config.source, Some(AsyncDebugConsoleSource::DebugProfile));
    }

    #[test]
    fn production_profile_keeps_tokio_console_disabled_by_default() {
        let config = resolve_async_debug_console_config(Profile::Production, None);
        assert!(!config.enabled);
        assert_eq!(config.source, None);
    }

    #[test]
    fn truthy_opt_in_env_enables_tokio_console_for_non_debug_profiles() {
        let config = resolve_async_debug_console_config(Profile::Chaos, Some("true"));
        assert!(config.enabled);
        assert_eq!(config.source, Some(AsyncDebugConsoleSource::EnvOptIn));
    }

    #[test]
    fn non_truthy_opt_in_env_does_not_enable_tokio_console() {
        let config = resolve_async_debug_console_config(Profile::Introspection, Some("0"));
        assert!(!config.enabled);
        assert_eq!(config.source, None);
    }

    #[test]
    fn opt_in_env_name_is_stable_for_runbooks() {
        assert_eq!(TOKIO_CONSOLE_OPT_IN_ENV_VAR, "GRIP_ENABLE_TOKIO_CONSOLE");
    }
}

use crate::cli::commands::Command;
use crate::cli::{Cli, HELP_CONVENTIONS};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedCli {
    pub command: ValidatedCommand,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidatedCommand {
    Login(LoginConfig),
    Http(HttpConfig),
    Tcp(TcpConfig),
    Status(StatusConfig),
    Logout,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoginConfig {
    pub token: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpConfig {
    pub port: u16,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TcpConfig {
    pub port: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusConfig {
    pub live: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliValidationError {
    LoginTokenEmpty,
    HttpPathInvalid(String),
}

impl fmt::Display for CliValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LoginTokenEmpty => write!(
                f,
                "login token cannot be empty.\n{}",
                validation_help_suffix()
            ),
            Self::HttpPathInvalid(path) => write!(
                f,
                "http --path `{path}` is invalid: it must start with `/` and contain no whitespace.\n{}",
                validation_help_suffix()
            ),
        }
    }
}

pub fn validate(cli: Cli) -> Result<ValidatedCli, CliValidationError> {
    let command = match cli.command {
        Command::Login(login) => {
            let token = login.token.trim().to_string();
            if token.is_empty() {
                return Err(CliValidationError::LoginTokenEmpty);
            }
            ValidatedCommand::Login(LoginConfig { token })
        }
        Command::Http(http) => {
            if !is_valid_http_path(&http.path) {
                return Err(CliValidationError::HttpPathInvalid(http.path));
            }
            ValidatedCommand::Http(HttpConfig {
                port: http.port,
                path: http.path,
            })
        }
        Command::Tcp(tcp) => ValidatedCommand::Tcp(TcpConfig { port: tcp.port }),
        Command::Status(status) => ValidatedCommand::Status(StatusConfig { live: status.live }),
        Command::Logout(_) => ValidatedCommand::Logout,
    };

    Ok(ValidatedCli { command })
}

fn is_valid_http_path(path: &str) -> bool {
    path.starts_with('/') && !path.chars().any(char::is_whitespace)
}

fn validation_help_suffix() -> String {
    format!(
        "Usage/configuration errors exit with code 2.\n{}",
        HELP_CONVENTIONS
    )
}

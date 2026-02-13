use crate::cli::commands::Command;
use crate::cli::Cli;
use miette::Diagnostic;
use thiserror::Error;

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

#[derive(Debug, Clone, PartialEq, Eq, Error, Diagnostic)]
pub enum CliValidationError {
    #[error("login token cannot be empty")]
    #[diagnostic(
        code(grip::cli::login_token_empty),
        help("Pass a non-empty `--token` value, for example `grip login --token <TOKEN>`.")
    )]
    LoginTokenEmpty,
    #[error("http --path `{0}` is invalid: it must start with `/` and contain no whitespace")]
    #[diagnostic(
        code(grip::cli::http_path_invalid),
        help("Use a path such as `/` or `/api` with no whitespace.")
    )]
    HttpPathInvalid(String),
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

use crate::cli::commands::ssh::SshAction;
use crate::cli::commands::Command;
use crate::cli::Cli;
use crate::profile::{resolve_profile, Profile, ProfileError};
use miette::Diagnostic;
use std::env;
use std::path::PathBuf;
use thiserror::Error;
use ulid::Ulid;

const DEFAULT_EDGE_BASE_URL: &str = "http://localhost:8787";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedCli {
    pub profile: Profile,
    pub edge_base_url: String,
    pub command: ValidatedCommand,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidatedCommand {
    Login(LoginConfig),
    Http(HttpConfig),
    Tcp(TcpConfig),
    Ssh(SshConfig),
    SshList,
    SshSessions(String),
    SshInvite(String),
    SshStop(String),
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
    pub oneshot: bool,
    pub tunnel_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TcpConfig {
    pub port: u16,
    pub oneshot: bool,
    pub tunnel_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SshConfig {
    pub target: SshTarget,
    pub readonly: bool,
    pub approve: bool,
    pub ttl_secs: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SshTarget {
    LocalPty {
        cwd: Option<PathBuf>,
    },
    Docker {
        container: String,
        cwd: Option<PathBuf>,
    },
    OpenSsh {
        destination: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusConfig {
    pub live: bool,
}

#[derive(Debug, Error, Diagnostic)]
pub enum CliValidationError {
    #[error(transparent)]
    #[diagnostic(transparent)]
    Profile(#[from] ProfileError),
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
    #[error("http --tunnel-id `{0}` is invalid: expected a ULID")]
    #[diagnostic(
        code(grip::cli::http_tunnel_id_invalid),
        help("Use a valid ULID, for example `01khnmrv31bsawtp3k4t0p44dv`.")
    )]
    HttpTunnelIdInvalid(String),
    #[error("tcp --tunnel-id `{0}` is invalid: expected a ULID")]
    #[diagnostic(
        code(grip::cli::tcp_tunnel_id_invalid),
        help("Use a valid ULID, for example `01khnmrv31bsawtp3k4t0p44dv`.")
    )]
    TcpTunnelIdInvalid(String),
    #[error("ssh --ttl-secs must be between 60 and 86400 seconds")]
    #[diagnostic(
        code(grip::cli::ssh_ttl_invalid),
        help("Choose a share lifetime from 60 seconds to 86400 seconds.")
    )]
    SshTtlInvalid,
    #[error("ssh target `{0}` is invalid")]
    #[diagnostic(
        code(grip::cli::ssh_target_invalid),
        help("Use `grip ssh`, `grip ssh --docker <container>`, or `grip ssh --ssh user@host`.")
    )]
    SshTargetInvalid(String),
    #[error("ssh share ID `{0}` is invalid")]
    #[diagnostic(
        code(grip::cli::ssh_share_id_invalid),
        help("Use the share ID printed by `grip ssh` or shown by `grip ssh list`.")
    )]
    SshShareIdInvalid(String),
    #[error("edge base URL cannot be empty")]
    #[diagnostic(
        code(grip::cli::edge_url_empty),
        help(
            "Set a non-empty edge URL with `--edge-url` or `GRIP_EDGE_BASE_URL`, for example `http://localhost:8787`."
        )
    )]
    EdgeUrlEmpty,
}

pub fn validate(cli: Cli) -> Result<ValidatedCli, CliValidationError> {
    let profile = resolve_profile(cli.profile.as_deref())?.profile;
    let edge_base_url = resolve_edge_base_url(cli.edge_url.as_deref())?;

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
            let tunnel_id = match http.tunnel_id {
                Some(tunnel_id) => Some(
                    normalize_ulid(tunnel_id.as_str())
                        .ok_or(CliValidationError::HttpTunnelIdInvalid(tunnel_id))?,
                ),
                None => None,
            };
            ValidatedCommand::Http(HttpConfig {
                port: http.port,
                path: http.path,
                oneshot: http.oneshot,
                tunnel_id,
            })
        }
        Command::Tcp(tcp) => {
            let tunnel_id = match tcp.tunnel_id {
                Some(tunnel_id) => Some(
                    normalize_ulid(tunnel_id.as_str())
                        .ok_or(CliValidationError::TcpTunnelIdInvalid(tunnel_id))?,
                ),
                None => None,
            };
            ValidatedCommand::Tcp(TcpConfig {
                port: tcp.port,
                oneshot: tcp.oneshot,
                tunnel_id,
            })
        }
        Command::Ssh(ssh) => {
            match ssh.action {
                Some(SshAction::List) => {
                    return Ok(ValidatedCli {
                        profile,
                        edge_base_url,
                        command: ValidatedCommand::SshList,
                    })
                }
                Some(SshAction::Sessions { share_id }) => {
                    let share_id = normalize_ulid(share_id.as_str())
                        .ok_or(CliValidationError::SshShareIdInvalid(share_id))?;
                    return Ok(ValidatedCli {
                        profile,
                        edge_base_url,
                        command: ValidatedCommand::SshSessions(share_id),
                    });
                }
                Some(SshAction::Invite { share_id }) => {
                    let share_id = normalize_ulid(share_id.as_str())
                        .ok_or(CliValidationError::SshShareIdInvalid(share_id))?;
                    return Ok(ValidatedCli {
                        profile,
                        edge_base_url,
                        command: ValidatedCommand::SshInvite(share_id),
                    });
                }
                Some(SshAction::Stop { share_id }) => {
                    let share_id = normalize_ulid(share_id.as_str())
                        .ok_or(CliValidationError::SshShareIdInvalid(share_id))?;
                    return Ok(ValidatedCli {
                        profile,
                        edge_base_url,
                        command: ValidatedCommand::SshStop(share_id),
                    });
                }
                None => {}
            }
            if !(60..=86_400).contains(&ssh.ttl_secs) {
                return Err(CliValidationError::SshTtlInvalid);
            }
            let target = if let Some(destination) = ssh.ssh {
                let destination = destination.trim().to_string();
                if destination.is_empty()
                    || destination.starts_with('-')
                    || destination.chars().any(char::is_whitespace)
                {
                    return Err(CliValidationError::SshTargetInvalid(destination));
                }
                SshTarget::OpenSsh { destination }
            } else if let Some(container) = ssh.docker {
                let container = container.trim().to_string();
                if container.is_empty()
                    || container.starts_with('-')
                    || container.chars().any(char::is_whitespace)
                {
                    return Err(CliValidationError::SshTargetInvalid(container));
                }
                SshTarget::Docker {
                    container,
                    cwd: ssh.cwd,
                }
            } else {
                if let Some(path) = ssh.cwd.as_ref() {
                    if !path.is_dir() {
                        return Err(CliValidationError::SshTargetInvalid(
                            path.display().to_string(),
                        ));
                    }
                }
                SshTarget::LocalPty { cwd: ssh.cwd }
            };

            ValidatedCommand::Ssh(SshConfig {
                target,
                readonly: ssh.readonly,
                approve: ssh.approve,
                ttl_secs: ssh.ttl_secs,
            })
        }
        Command::Status(status) => ValidatedCommand::Status(StatusConfig { live: status.live }),
        Command::Logout(_) => ValidatedCommand::Logout,
    };

    Ok(ValidatedCli {
        profile,
        edge_base_url,
        command,
    })
}

fn is_valid_http_path(path: &str) -> bool {
    path.starts_with('/') && !path.chars().any(char::is_whitespace)
}

fn normalize_ulid(value: &str) -> Option<String> {
    let normalized = value.trim().to_ascii_lowercase();
    if normalized.is_empty() {
        return None;
    }
    let upper = normalized.to_ascii_uppercase();
    Ulid::from_string(&upper).ok().map(|_| normalized)
}

fn resolve_edge_base_url(cli_value: Option<&str>) -> Result<String, CliValidationError> {
    if let Some(value) = cli_value {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            return Err(CliValidationError::EdgeUrlEmpty);
        }
        return Ok(trimmed.to_string());
    }

    if let Ok(value) = env::var("GRIP_EDGE_BASE_URL") {
        let trimmed = value.trim().to_string();
        if trimmed.is_empty() {
            return Err(CliValidationError::EdgeUrlEmpty);
        }
        return Ok(trimmed);
    }

    Ok(DEFAULT_EDGE_BASE_URL.to_string())
}

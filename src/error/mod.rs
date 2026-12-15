use crate::cli::validation::CliValidationError;
use crate::control_api::ControlApiError;
use crate::domain::connection_fsm::IllegalTransitionError;
use crate::domain::id::IdValidationError;
use crate::runtime::actor::WorkerKind;
use miette::Diagnostic;
use std::fmt::Display;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum GripError {
    #[error(transparent)]
    CliValidation(#[from] CliValidationError),
    #[error(transparent)]
    CliRuntime(#[from] CliRuntimeError),
    #[error(transparent)]
    ControlApi(#[from] ControlApiError),
    #[error(transparent)]
    Domain(#[from] DomainError),
    #[error(transparent)]
    Runtime(#[from] RuntimeError),
    #[error(transparent)]
    Transport(#[from] TransportError),
}

impl GripError {
    pub fn exit_code(&self) -> u8 {
        match self {
            Self::CliValidation(_) => 2,
            Self::CliRuntime(_)
            | Self::ControlApi(_)
            | Self::Domain(_)
            | Self::Runtime(_)
            | Self::Transport(_) => 10,
        }
    }
}

impl Diagnostic for GripError {
    fn code<'a>(&'a self) -> Option<Box<dyn Display + 'a>> {
        match self {
            Self::CliValidation(err) => Diagnostic::code(err),
            Self::CliRuntime(err) => Diagnostic::code(err),
            Self::ControlApi(err) => Diagnostic::code(err),
            Self::Domain(err) => Diagnostic::code(err),
            Self::Runtime(err) => Diagnostic::code(err),
            Self::Transport(err) => Diagnostic::code(err),
        }
    }

    fn help<'a>(&'a self) -> Option<Box<dyn Display + 'a>> {
        match self {
            Self::CliValidation(err) => Diagnostic::help(err),
            Self::CliRuntime(err) => Diagnostic::help(err),
            Self::ControlApi(err) => Diagnostic::help(err),
            Self::Domain(err) => Diagnostic::help(err),
            Self::Runtime(err) => Diagnostic::help(err),
            Self::Transport(err) => Diagnostic::help(err),
        }
    }

    fn diagnostic_source(&self) -> Option<&dyn Diagnostic> {
        match self {
            Self::CliValidation(err) => Some(err),
            Self::CliRuntime(err) => Some(err),
            Self::ControlApi(err) => Some(err),
            Self::Domain(err) => Some(err),
            Self::Runtime(err) => Some(err),
            Self::Transport(err) => Some(err),
        }
    }
}

#[derive(Debug, Error)]
pub enum CliRuntimeError {
    #[error("edge base URL `{0}` is invalid")]
    EdgeUrlInvalid(String),
    #[error("stored auth token is missing")]
    AuthTokenMissing,
    #[error("stored auth token is empty")]
    AuthTokenEmpty,
    #[error("failed to persist auth token to `{path}`")]
    AuthTokenStoreFailed {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to clear auth token from `{path}`")]
    AuthTokenClearFailed {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to read auth token from `{path}`")]
    AuthTokenReadFailed {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to access local SSH invite state at `{path}`")]
    SshInviteStateFailed {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("edge request to `{url}` failed")]
    EdgeRequestFailed {
        url: String,
        #[source]
        source: reqwest::Error,
    },
    #[error("edge returned status {status} for `{url}`")]
    EdgeResponseInvalid {
        status: u16,
        url: String,
        body: String,
    },
    #[error("failed to bind local HTTP relay on `{address}`")]
    HttpRelayBindFailed {
        address: String,
        #[source]
        source: std::io::Error,
    },
    #[error("local HTTP relay stopped unexpectedly")]
    HttpRelayStoppedUnexpectedly,
    #[error("local HTTP relay task join failed")]
    HttpRelayJoinFailed {
        #[source]
        source: tokio::task::JoinError,
    },
    #[error("local HTTP relay server failed")]
    HttpRelayServeFailed {
        #[source]
        source: std::io::Error,
    },
    #[error("SSH share failed: {0}")]
    SshSessionFailed(String),
    #[error("failed while waiting for interrupt signal")]
    SignalWaitFailed {
        #[source]
        source: std::io::Error,
    },
}

impl Diagnostic for CliRuntimeError {
    fn code<'a>(&'a self) -> Option<Box<dyn Display + 'a>> {
        Some(Box::new(match self {
            Self::EdgeUrlInvalid(_) => "grip::cli::edge_url_invalid",
            Self::AuthTokenMissing => "grip::cli::auth_token_missing",
            Self::AuthTokenEmpty => "grip::cli::auth_token_empty",
            Self::AuthTokenStoreFailed { .. } => "grip::cli::auth_token_store_failed",
            Self::AuthTokenClearFailed { .. } => "grip::cli::auth_token_clear_failed",
            Self::AuthTokenReadFailed { .. } => "grip::cli::auth_token_read_failed",
            Self::SshInviteStateFailed { .. } => "grip::cli::ssh_invite_state_failed",
            Self::EdgeRequestFailed { .. } => "grip::cli::edge_request_failed",
            Self::EdgeResponseInvalid { .. } => "grip::cli::edge_response_invalid",
            Self::HttpRelayBindFailed { .. } => "grip::cli::http_relay_bind_failed",
            Self::HttpRelayStoppedUnexpectedly => "grip::cli::http_relay_stopped_unexpectedly",
            Self::HttpRelayJoinFailed { .. } => "grip::cli::http_relay_join_failed",
            Self::HttpRelayServeFailed { .. } => "grip::cli::http_relay_serve_failed",
            Self::SshSessionFailed(_) => "grip::cli::ssh_session_failed",
            Self::SignalWaitFailed { .. } => "grip::cli::signal_wait_failed",
        }))
    }

    fn help<'a>(&'a self) -> Option<Box<dyn Display + 'a>> {
        Some(Box::new(match self {
            Self::EdgeUrlInvalid(_) => "Set a valid edge base URL such as `http://localhost:8787`.",
            Self::AuthTokenMissing => {
                "Run `grip login --token <TOKEN>` or set `GRIP_TOKEN` for this shell."
            }
            Self::AuthTokenEmpty => "Run `grip login --token <TOKEN>` to overwrite the token file.",
            Self::AuthTokenStoreFailed { .. } => {
                "Ensure the token directory is writable, then retry."
            }
            Self::AuthTokenClearFailed { .. } => "Check file permissions and retry.",
            Self::AuthTokenReadFailed { .. } => {
                "Run `grip login --token <TOKEN>` to refresh local auth state."
            }
            Self::SshInviteStateFailed { .. } => {
                "Keep the `grip ssh` owner process running and ensure `~/.grip/ssh-shares` is private and writable."
            }
            Self::EdgeRequestFailed { .. } => "Verify edge health and connectivity, then retry.",
            Self::EdgeResponseInvalid { .. } => {
                "Inspect edge logs and response payload for remediation details."
            }
            Self::HttpRelayBindFailed { .. } => "Ensure a free local port is available and retry.",
            Self::HttpRelayStoppedUnexpectedly => {
                "Restart `grip http` and inspect local process logs."
            }
            Self::HttpRelayJoinFailed { .. } | Self::HttpRelayServeFailed { .. } => {
                "Restart `grip http`; if persistent, inspect local runtime errors."
            }
            Self::SshSessionFailed(_) => {
                "Check the local PTY target and edge authentication, then restart `grip ssh`."
            }
            Self::SignalWaitFailed { .. } => {
                "Retry; if this persists, stop the process manually with SIGTERM."
            }
        }))
    }
}

#[derive(Debug, Error)]
pub enum DomainError {
    #[error("invalid domain identifier")]
    InvalidId {
        #[source]
        source: IdValidationError,
    },
    #[error("illegal connection state transition")]
    IllegalTransition {
        #[source]
        source: IllegalTransitionError,
    },
}

impl From<IdValidationError> for DomainError {
    fn from(source: IdValidationError) -> Self {
        Self::InvalidId { source }
    }
}

impl From<IllegalTransitionError> for DomainError {
    fn from(source: IllegalTransitionError) -> Self {
        Self::IllegalTransition { source }
    }
}

#[derive(Debug, Error)]
pub enum RuntimeError {
    #[error("operator runtime failure: {message}")]
    OperatorFailure { message: String },
    #[error("control-plane mailbox for actor `{actor}` is full at capacity {capacity}")]
    MailboxOverflow { actor: WorkerKind, capacity: usize },
    #[error(
        "shutdown drain exceeded deadline ({deadline_ms}ms); timed out workers: {timed_out_workers:?}"
    )]
    ShutdownTimeout {
        deadline_ms: u64,
        timed_out_workers: Vec<WorkerKind>,
    },
}

#[derive(Debug, Error)]
pub enum TransportError {
    #[error("transport I/O failure during {operation}")]
    Io {
        operation: &'static str,
        #[source]
        source: std::io::Error,
    },
}

impl Diagnostic for DomainError {
    fn code<'a>(&'a self) -> Option<Box<dyn Display + 'a>> {
        match self {
            Self::InvalidId { .. } => Some(Box::new("grip::domain::invalid_id")),
            Self::IllegalTransition { .. } => Some(Box::new("grip::domain::illegal_transition")),
        }
    }

    fn help<'a>(&'a self) -> Option<Box<dyn Display + 'a>> {
        match self {
            Self::InvalidId { .. } => Some(Box::new(
                "Provide a non-zero identifier value within the supported numeric range.",
            )),
            Self::IllegalTransition { .. } => Some(Box::new(
                "Apply an event that is legal for the current connection state.",
            )),
        }
    }
}

impl Diagnostic for RuntimeError {
    fn code<'a>(&'a self) -> Option<Box<dyn Display + 'a>> {
        match self {
            Self::OperatorFailure { .. } => Some(Box::new("grip::runtime::operator_failure")),
            Self::MailboxOverflow { actor, .. } => Some(Box::new(actor.overload_error_code())),
            Self::ShutdownTimeout { .. } => Some(Box::new("grip::runtime::shutdown_timeout")),
        }
    }

    fn help<'a>(&'a self) -> Option<Box<dyn Display + 'a>> {
        match self {
            Self::OperatorFailure { .. } => Some(Box::new(
                "Inspect logs and retry. If persistent, restart the process.",
            )),
            Self::MailboxOverflow { .. } => Some(Box::new(
                "Reduce control-plane command rate or use a larger mailbox capacity profile.",
            )),
            Self::ShutdownTimeout { .. } => Some(Box::new(
                "Check blocked workers, then increase shutdown grace period or reduce in-flight work.",
            )),
        }
    }
}

impl Diagnostic for TransportError {
    fn code<'a>(&'a self) -> Option<Box<dyn Display + 'a>> {
        match self {
            Self::Io { .. } => Some(Box::new("grip::transport::io_failure")),
        }
    }

    fn help<'a>(&'a self) -> Option<Box<dyn Display + 'a>> {
        match self {
            Self::Io { .. } => Some(Box::new(
                "Check transport connectivity and retry the operation.",
            )),
        }
    }
}

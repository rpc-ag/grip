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
            Self::ControlApi(_) | Self::Domain(_) | Self::Runtime(_) | Self::Transport(_) => 10,
        }
    }
}

impl Diagnostic for GripError {
    fn code<'a>(&'a self) -> Option<Box<dyn Display + 'a>> {
        match self {
            Self::CliValidation(err) => Diagnostic::code(err),
            Self::ControlApi(err) => Diagnostic::code(err),
            Self::Domain(err) => Diagnostic::code(err),
            Self::Runtime(err) => Diagnostic::code(err),
            Self::Transport(err) => Diagnostic::code(err),
        }
    }

    fn help<'a>(&'a self) -> Option<Box<dyn Display + 'a>> {
        match self {
            Self::CliValidation(err) => Diagnostic::help(err),
            Self::ControlApi(err) => Diagnostic::help(err),
            Self::Domain(err) => Diagnostic::help(err),
            Self::Runtime(err) => Diagnostic::help(err),
            Self::Transport(err) => Diagnostic::help(err),
        }
    }

    fn diagnostic_source(&self) -> Option<&dyn Diagnostic> {
        match self {
            Self::CliValidation(err) => Some(err),
            Self::ControlApi(err) => Some(err),
            Self::Domain(err) => Some(err),
            Self::Runtime(err) => Some(err),
            Self::Transport(err) => Some(err),
        }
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

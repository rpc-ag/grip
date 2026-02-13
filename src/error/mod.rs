use crate::cli::validation::CliValidationError;
use crate::control_api::ControlApiError;
use miette::Diagnostic;
use std::fmt::Display;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum GripError {
    #[error(transparent)]
    CliValidation(#[from] CliValidationError),
    #[error(transparent)]
    ControlApi(#[from] ControlApiError),
    #[error("operator runtime failure: {message}")]
    OperatorRuntime { message: String },
}

impl Diagnostic for GripError {
    fn code<'a>(&'a self) -> Option<Box<dyn Display + 'a>> {
        match self {
            Self::CliValidation(err) => Diagnostic::code(err),
            Self::ControlApi(err) => Diagnostic::code(err),
            Self::OperatorRuntime { .. } => Some(Box::new("grip::runtime::operator_failure")),
        }
    }

    fn help<'a>(&'a self) -> Option<Box<dyn Display + 'a>> {
        match self {
            Self::CliValidation(err) => Diagnostic::help(err),
            Self::ControlApi(err) => Diagnostic::help(err),
            Self::OperatorRuntime { .. } => Some(Box::new(
                "Inspect logs and retry. If persistent, restart the process.",
            )),
        }
    }

    fn diagnostic_source(&self) -> Option<&dyn Diagnostic> {
        match self {
            Self::CliValidation(err) => Some(err),
            Self::ControlApi(err) => Some(err),
            Self::OperatorRuntime { .. } => None,
        }
    }
}

impl GripError {
    pub fn exit_code(&self) -> u8 {
        match self {
            Self::CliValidation(_) => 2,
            Self::ControlApi(_) | Self::OperatorRuntime { .. } => 10,
        }
    }
}

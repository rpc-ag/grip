use std::fmt::{self, Display};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MailboxMode {
    Running,
    Draining,
    RejectingNew,
    Stopped,
}

impl MailboxMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Draining => "draining",
            Self::RejectingNew => "rejecting_new",
            Self::Stopped => "stopped",
        }
    }

    pub fn accepts_new(self) -> bool {
        matches!(self, Self::Running)
    }
}

impl Display for MailboxMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum MailboxModeTransitionError {
    #[error("invalid mailbox mode transition: {from} -> {to}")]
    InvalidTransition { from: MailboxMode, to: MailboxMode },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MailboxModeState {
    mode: MailboxMode,
}

impl MailboxModeState {
    pub fn new() -> Self {
        Self {
            mode: MailboxMode::Running,
        }
    }

    pub fn mode(self) -> MailboxMode {
        self.mode
    }

    pub fn transition(&mut self, next: MailboxMode) -> Result<(), MailboxModeTransitionError> {
        if self.mode == next {
            return Ok(());
        }

        let valid = matches!(
            (self.mode, next),
            (MailboxMode::Running, MailboxMode::Draining)
                | (MailboxMode::Draining, MailboxMode::RejectingNew)
                | (MailboxMode::RejectingNew, MailboxMode::Stopped)
        );

        if !valid {
            return Err(MailboxModeTransitionError::InvalidTransition {
                from: self.mode,
                to: next,
            });
        }

        self.mode = next;
        Ok(())
    }
}

impl Default for MailboxModeState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::{MailboxMode, MailboxModeState, MailboxModeTransitionError};

    #[test]
    fn mailbox_mode_state_accepts_linear_transition_path() {
        let mut state = MailboxModeState::new();
        assert_eq!(state.mode(), MailboxMode::Running);
        assert!(state.mode().accepts_new());

        state
            .transition(MailboxMode::Draining)
            .expect("running -> draining should be valid");
        assert_eq!(state.mode(), MailboxMode::Draining);
        assert!(!state.mode().accepts_new());

        state
            .transition(MailboxMode::RejectingNew)
            .expect("draining -> rejecting_new should be valid");
        assert_eq!(state.mode(), MailboxMode::RejectingNew);
        assert!(!state.mode().accepts_new());

        state
            .transition(MailboxMode::Stopped)
            .expect("rejecting_new -> stopped should be valid");
        assert_eq!(state.mode(), MailboxMode::Stopped);
    }

    #[test]
    fn mailbox_mode_state_rejects_invalid_transition() {
        let mut state = MailboxModeState::new();
        let err = state
            .transition(MailboxMode::Stopped)
            .expect_err("running -> stopped must be rejected");
        assert_eq!(
            err,
            MailboxModeTransitionError::InvalidTransition {
                from: MailboxMode::Running,
                to: MailboxMode::Stopped,
            }
        );
    }
}

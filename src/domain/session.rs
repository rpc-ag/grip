//! Typestate session transitions for auth/session-critical flow.
//!
//! ```compile_fail
//! use grip::domain::id::SessionId;
//! use grip::domain::session::Session;
//!
//! let id = SessionId::try_from(10_u64).unwrap();
//! let handshaking = Session::new(id);
//! let _invalid = handshaking.begin_draining();
//! ```
//!
//! ```compile_fail
//! use grip::domain::id::SessionId;
//! use grip::domain::session::Session;
//!
//! let id = SessionId::try_from(10_u64).unwrap();
//! let active = Session::new(id).activate();
//! let _invalid = active.activate();
//! ```

use crate::domain::id::SessionId;
use std::marker::PhantomData;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Handshaking;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Active;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Draining;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Session<State> {
    id: SessionId,
    _state: PhantomData<State>,
}

impl<State> Session<State> {
    pub fn id(self) -> SessionId {
        self.id
    }
}

impl Session<Handshaking> {
    pub fn new(id: SessionId) -> Self {
        Self {
            id,
            _state: PhantomData,
        }
    }

    pub fn activate(self) -> Session<Active> {
        Session {
            id: self.id,
            _state: PhantomData,
        }
    }
}

impl Session<Active> {
    pub fn begin_draining(self) -> Session<Draining> {
        Session {
            id: self.id,
            _state: PhantomData,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Active, Draining, Handshaking, Session};
    use crate::domain::id::SessionId;

    fn assert_handshaking(_: Session<Handshaking>) {}
    fn assert_active(_: Session<Active>) {}
    fn assert_draining(_: Session<Draining>) {}

    #[test]
    fn session_typestate_transitions_follow_legal_flow() {
        let id = SessionId::try_from(42_u64).expect("session id should be valid");

        let handshaking = Session::new(id);
        assert_handshaking(handshaking);
        assert_eq!(handshaking.id(), id);

        let active = handshaking.activate();
        assert_active(active);
        assert_eq!(active.id(), id);

        let draining = active.begin_draining();
        assert_draining(draining);
        assert_eq!(draining.id(), id);
    }
}

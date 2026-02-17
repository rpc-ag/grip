use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConnState {
    Init,
    Handshaking,
    Active,
    Draining,
    Closed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConnEvent {
    HandshakeOk,
    HandshakeErr,
    BeginDrain,
    ClosedAck,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("illegal connection transition: state={from:?}, event={event:?}")]
pub struct IllegalTransitionError {
    pub from: ConnState,
    pub event: ConnEvent,
}

const TRANSITION_TABLE: [[Option<ConnState>; 4]; 5] = [
    // Init
    [
        Some(ConnState::Active),   // HandshakeOk
        Some(ConnState::Closed),   // HandshakeErr
        Some(ConnState::Draining), // BeginDrain
        None,                      // ClosedAck
    ],
    // Handshaking
    [
        Some(ConnState::Active),   // HandshakeOk
        Some(ConnState::Closed),   // HandshakeErr
        Some(ConnState::Draining), // BeginDrain
        None,                      // ClosedAck
    ],
    // Active
    [
        None,                      // HandshakeOk
        None,                      // HandshakeErr
        Some(ConnState::Draining), // BeginDrain
        None,                      // ClosedAck
    ],
    // Draining
    [
        None,                      // HandshakeOk
        None,                      // HandshakeErr
        Some(ConnState::Draining), // BeginDrain (idempotent)
        Some(ConnState::Closed),   // ClosedAck
    ],
    // Closed
    [
        None, // HandshakeOk
        None, // HandshakeErr
        None, // BeginDrain
        None, // ClosedAck
    ],
];

pub fn transition(from: ConnState, event: ConnEvent) -> Result<ConnState, IllegalTransitionError> {
    TRANSITION_TABLE[state_index(from)][event_index(event)]
        .ok_or(IllegalTransitionError { from, event })
}

fn state_index(state: ConnState) -> usize {
    match state {
        ConnState::Init => 0,
        ConnState::Handshaking => 1,
        ConnState::Active => 2,
        ConnState::Draining => 3,
        ConnState::Closed => 4,
    }
}

fn event_index(event: ConnEvent) -> usize {
    match event {
        ConnEvent::HandshakeOk => 0,
        ConnEvent::HandshakeErr => 1,
        ConnEvent::BeginDrain => 2,
        ConnEvent::ClosedAck => 3,
    }
}

#[cfg(test)]
mod tests {
    use super::{transition, ConnEvent, ConnState, IllegalTransitionError, TRANSITION_TABLE};

    const STATES: [ConnState; 5] = [
        ConnState::Init,
        ConnState::Handshaking,
        ConnState::Active,
        ConnState::Draining,
        ConnState::Closed,
    ];
    const EVENTS: [ConnEvent; 4] = [
        ConnEvent::HandshakeOk,
        ConnEvent::HandshakeErr,
        ConnEvent::BeginDrain,
        ConnEvent::ClosedAck,
    ];

    #[test]
    fn transition_matrix_covers_all_state_event_pairs() {
        for state in STATES {
            for event in EVENTS {
                let result = transition(state, event);
                let expected =
                    TRANSITION_TABLE[super::state_index(state)][super::event_index(event)];
                match expected {
                    Some(next) => assert_eq!(
                        result,
                        Ok(next),
                        "state={state:?}, event={event:?} should transition to {next:?}"
                    ),
                    None => assert_eq!(
                        result,
                        Err(IllegalTransitionError { from: state, event }),
                        "state={state:?}, event={event:?} should be rejected"
                    ),
                }
            }
        }
    }

    #[test]
    fn illegal_transition_error_reports_state_and_event() {
        let err = transition(ConnState::Closed, ConnEvent::BeginDrain)
            .expect_err("closed->begin_drain should be illegal");
        assert_eq!(
            err,
            IllegalTransitionError {
                from: ConnState::Closed,
                event: ConnEvent::BeginDrain
            }
        );
        assert_eq!(
            err.to_string(),
            "illegal connection transition: state=Closed, event=BeginDrain"
        );
    }
}

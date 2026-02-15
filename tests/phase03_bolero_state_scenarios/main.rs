use bolero::check;
use grip::domain::connection_fsm::{transition, ConnEvent, ConnState};

fn main() {
    check!().with_type::<Vec<u8>>().for_each(|input| {
        let mut state = ConnState::Init;
        let mut reached_closed = false;

        for byte in input {
            let event = to_event(*byte);
            match transition(state, event) {
                Ok(next) => {
                    if reached_closed {
                        panic!(
                            "state machine accepted transition after closure: previous={state:?}, event={event:?}, next={next:?}"
                        );
                    }
                    state = next;
                    if state == ConnState::Closed {
                        reached_closed = true;
                    }
                }
                Err(err) => {
                    assert_eq!(err.from, state);
                    assert_eq!(err.event, event);
                }
            }
        }

        if reached_closed {
            for event in [
                ConnEvent::HandshakeOk,
                ConnEvent::HandshakeErr,
                ConnEvent::BeginDrain,
                ConnEvent::ClosedAck,
            ] {
                assert!(
                    transition(ConnState::Closed, event).is_err(),
                    "closed state must remain terminal for event {event:?}"
                );
            }
        }
    });
}

fn to_event(byte: u8) -> ConnEvent {
    match byte % 4 {
        0 => ConnEvent::HandshakeOk,
        1 => ConnEvent::HandshakeErr,
        2 => ConnEvent::BeginDrain,
        _ => ConnEvent::ClosedAck,
    }
}

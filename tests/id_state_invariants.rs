use grip::domain::connection_fsm::{transition, ConnEvent, ConnState};
use grip::domain::id::{ConnectionId, IdValidationError, SessionId, TunnelId};

const FIXED_SEED: u64 = 0x5EED_5EED_A11C_E001;
const ID_CASES: usize = 1024;
const WALK_STEPS: usize = 256;

const EVENTS: [ConnEvent; 4] = [
    ConnEvent::HandshakeOk,
    ConnEvent::HandshakeErr,
    ConnEvent::BeginDrain,
    ConnEvent::ClosedAck,
];

const STATES: [ConnState; 5] = [
    ConnState::Init,
    ConnState::Handshaking,
    ConnState::Active,
    ConnState::Draining,
    ConnState::Closed,
];

fn next_lcg(seed: &mut u64) -> u64 {
    *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
    *seed
}

fn generated_candidate(seed: &mut u64, index: usize) -> u64 {
    match index % 6 {
        0 => 0,
        1 => u32::MAX as u64 + 1 + (next_lcg(seed) % 128),
        2 => 1,
        _ => (next_lcg(seed) & (u32::MAX as u64)).max(1),
    }
}

macro_rules! assert_id_invariants_for {
    ($ty:ty, $id_name:literal, $seed_bias:expr) => {{
        let mut seed = FIXED_SEED ^ $seed_bias;
        for index in 0..ID_CASES {
            let candidate = generated_candidate(&mut seed, index);
            match <$ty>::try_from(candidate) {
                Ok(id) => {
                    assert!(
                        candidate >= 1 && candidate <= u32::MAX as u64,
                        "{} accepted invalid candidate {}",
                        $id_name,
                        candidate
                    );
                    let roundtrip: u64 = id.into();
                    assert_eq!(roundtrip, candidate);

                    let roundtrip_from_u32 = <$ty>::try_from(candidate as u32)
                        .expect("u32 conversion should match valid u64 conversion");
                    let roundtrip_from_u32: u64 = roundtrip_from_u32.into();
                    assert_eq!(roundtrip_from_u32, candidate);
                }
                Err(IdValidationError::Zero { id_type }) => {
                    assert_eq!(id_type, $id_name);
                    assert_eq!(candidate, 0);
                }
                Err(IdValidationError::OutOfRange {
                    id_type,
                    value,
                    max,
                }) => {
                    assert_eq!(id_type, $id_name);
                    assert_eq!(value, candidate);
                    assert_eq!(max, u32::MAX as u64);
                    assert!(candidate > u32::MAX as u64);
                }
            }
        }
    }};
}

#[test]
fn id_newtypes_preserve_non_zero_u32_invariant_with_fixed_seed() {
    assert_id_invariants_for!(ConnectionId, "ConnectionId", 0x11);
    assert_id_invariants_for!(SessionId, "SessionId", 0x22);
    assert_id_invariants_for!(TunnelId, "TunnelId", 0x33);
}

#[test]
fn connection_state_machine_preserves_terminal_closed_state_with_fixed_seed_walks() {
    for (start_index, start_state) in STATES.into_iter().enumerate() {
        let mut seed = FIXED_SEED ^ ((start_index as u64) << 8);
        let mut state = start_state;
        let mut reached_closed = state == ConnState::Closed;

        for _ in 0..WALK_STEPS {
            let event = EVENTS[(next_lcg(&mut seed) % EVENTS.len() as u64) as usize];
            let outcome = transition(state, event);

            if reached_closed {
                let err = outcome.expect_err("Closed must remain terminal in all future steps");
                assert_eq!(err.from, ConnState::Closed);
                assert_eq!(err.event, event);
                continue;
            }

            match outcome {
                Ok(next_state) => {
                    if state == ConnState::Draining && event == ConnEvent::BeginDrain {
                        assert_eq!(next_state, ConnState::Draining);
                    }
                    if state == ConnState::Draining && event == ConnEvent::ClosedAck {
                        assert_eq!(next_state, ConnState::Closed);
                    }

                    if next_state == ConnState::Closed {
                        reached_closed = true;
                    }
                    state = next_state;
                }
                Err(err) => {
                    assert_eq!(err.from, state);
                    assert_eq!(err.event, event);
                }
            }
        }
    }
}

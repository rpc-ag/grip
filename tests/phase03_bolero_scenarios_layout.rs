use std::fs;

#[test]
fn phase03_bolero_targets_include_protocol_and_stateful_invariants() {
    let protocol = fs::read_to_string("tests/phase03_bolero_scenarios/main.rs")
        .expect("protocol bolero target should exist");
    let state = fs::read_to_string("tests/phase03_bolero_state_scenarios/main.rs")
        .expect("stateful bolero target should exist");

    assert!(protocol.contains("decode_frame"));
    assert!(protocol.contains("DecodeErrorClass::Malformed"));
    assert!(protocol.contains("DecodeErrorClass::UnsupportedVersion"));
    assert!(protocol.contains("check!().with_type::<Vec<u8>>()"));

    assert!(state.contains("connection_fsm"));
    assert!(state.contains("transition(state, event)"));
    assert!(state.contains("ConnState::Closed"));
    assert!(state.contains("check!().with_type::<Vec<u8>>()"));
}

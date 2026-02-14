use std::fs;

#[test]
fn protocol_state_invariants_proptest_doc_covers_ci_and_nightly_commands() {
    let doc = fs::read_to_string("docs/protocol-state-invariants-proptest.md")
        .expect("protocol/state invariants proptest doc should exist");

    assert!(doc.contains("# Protocol/State Invariants Proptest (Phase 03)"));
    assert!(doc.contains("DecodeErrorClass::Malformed"));
    assert!(doc.contains("DecodeErrorClass::UnsupportedVersion"));
    assert!(doc.contains("Connection FSM keeps `Closed` terminal"));
    assert!(doc.contains("PROPTEST_RNG_SEED=20260214"));
    assert!(doc.contains("PROPTEST_RNG_ALGORITHM=cc"));
    assert!(doc.contains("PROPTEST_CASES=256"));
    assert!(doc.contains("env -u PROPTEST_RNG_SEED"));
    assert!(doc.contains("PROPTEST_CASES=2048"));
    assert!(doc.contains("--test protocol_state_invariants_proptest"));
}

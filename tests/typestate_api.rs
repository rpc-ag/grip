use grip::domain::id::SessionId;
use grip::domain::session::Session;

#[test]
fn invalid_typestate_transitions_fail_to_compile() {
    let test_cases = trybuild::TestCases::new();
    test_cases.compile_fail("tests/ui/typestate_*.rs");
}

#[test]
fn legal_typestate_flow_is_available() {
    let id = SessionId::try_from(42_u64).expect("session id should be valid");

    let active = Session::new(id).activate();
    let draining = active.begin_draining();

    assert_eq!(draining.id(), id);
}

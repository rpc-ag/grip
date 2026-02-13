use std::fs;

#[test]
fn actor_ownership_adr_documents_locking_rules_and_phase_index_link() {
    let adr = fs::read_to_string("docs/adr/0006-actor-ownership-and-locking-rules.md")
        .expect("actor ownership ADR should exist");

    assert!(adr.contains("# ADR 0006: Actor Ownership and Locking Rules"));
    assert!(adr.contains("Actor task ownership is the default mutability model"));
    assert!(adr.contains("disallowed in Phase 01 runtime hot paths"));
    assert!(adr.contains("No lock is held across `.await`"));
    assert!(adr.contains("Lock acquisition order is global and consistent"));

    let phase_index =
        fs::read_to_string("plan/phases-index.md").expect("phase index should exist");
    assert!(phase_index.contains("## Phase References"));
    assert!(phase_index.contains("ADR 0006 - Actor Ownership and Locking Rules"));
    assert!(phase_index.contains("../docs/adr/0006-actor-ownership-and-locking-rules.md"));
}

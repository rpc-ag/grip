use std::fs;

#[test]
fn lock_hierarchy_policy_documents_global_order_and_no_await_rule() {
    let doc = fs::read_to_string("docs/lock-hierarchy-policy.md")
        .expect("lock hierarchy policy doc should exist");

    assert!(doc.contains("# Lock Hierarchy Policy (Phase 01)"));
    assert!(doc.contains("## Lock Order"));
    assert!(doc.contains(
        "ConfigState -> SessionIndex -> StreamIndex -> PersistenceIndex -> IntrospectionIndex"
    ));
    assert!(doc.contains("Reverse acquisition order is forbidden."));
    assert!(doc.contains("No lock is held across `.await`."));
    assert!(doc.contains("## Allowed Pattern"));
    assert!(doc.contains("## Forbidden Pattern"));
    assert!(doc.contains("docs/adr/0006-actor-ownership-and-locking-rules.md"));
}

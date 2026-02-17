use std::fs;

#[test]
fn phase01_documentation_contracts_doc_covers_tasks_120_through_125_and_runner() {
    let doc = fs::read_to_string("docs/phase01-documentation-contracts.md")
        .expect("phase01 documentation contracts doc should exist");

    assert!(doc.contains("# Phase 01 Documentation Contracts Closure"));
    assert!(doc.contains("`120`"));
    assert!(doc.contains("`121`"));
    assert!(doc.contains("`122`"));
    assert!(doc.contains("`123`"));
    assert!(doc.contains("`124`"));
    assert!(doc.contains("`125`"));
    assert!(doc.contains("phase01_actor_ownership_capacity_doc"));
    assert!(doc.contains("overload_tiering_adr"));
    assert!(doc.contains("global_resource_budget_adr"));
    assert!(doc.contains("supervision_policy_adr"));
    assert!(doc.contains("lock_hierarchy_policy_doc"));
    assert!(doc.contains("scripts/phase01-documentation-contracts-check.sh"));
}

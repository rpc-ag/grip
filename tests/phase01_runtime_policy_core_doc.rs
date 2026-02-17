use std::fs;

#[test]
fn phase01_runtime_policy_core_doc_covers_tasks_90_through_93_and_runner() {
    let doc = fs::read_to_string("docs/phase01-runtime-policy-core.md")
        .expect("phase01 runtime policy core doc should exist");

    assert!(doc.contains("# Phase 01 Runtime Policy Core Closure"));
    assert!(doc.contains("`90`"));
    assert!(doc.contains("`91`"));
    assert!(doc.contains("`92`"));
    assert!(doc.contains("`93`"));
    assert!(doc.contains("config_budget_validation"));
    assert!(doc.contains("runtime_budget_contract"));
    assert!(doc.contains("supervision_policy"));
    assert!(doc.contains("actor_supervision_wiring"));
    assert!(doc.contains("mailbox_mode_transitions"));
    assert!(doc.contains("overload_tiering_runtime_scaffold"));
    assert!(doc.contains("scripts/phase01-runtime-policy-core-check.sh"));
}

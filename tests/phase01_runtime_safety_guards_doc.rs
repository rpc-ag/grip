use std::fs;

#[test]
fn phase01_runtime_safety_guards_doc_covers_tasks_107_through_111_and_runner() {
    let doc = fs::read_to_string("docs/phase01-runtime-safety-guards.md")
        .expect("phase01 runtime safety guards doc should exist");

    assert!(doc.contains("# Phase 01 Runtime Safety Guards Closure"));
    assert!(doc.contains("`107`"));
    assert!(doc.contains("`108`"));
    assert!(doc.contains("`109`"));
    assert!(doc.contains("`110`"));
    assert!(doc.contains("`111`"));
    assert!(doc.contains("config_budget_validation"));
    assert!(doc.contains("supervision_policy"));
    assert!(doc.contains("fairness_starvation"));
    assert!(doc.contains("saturation_guardrail"));
    assert!(doc.contains("isolation_pool_saturation"));
    assert!(doc.contains("scripts/phase01-runtime-safety-guards-check.sh"));
}

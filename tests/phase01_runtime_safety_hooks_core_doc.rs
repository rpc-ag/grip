use std::fs;

#[test]
fn phase01_runtime_safety_hooks_core_doc_covers_tasks_94_through_96_and_runner() {
    let doc = fs::read_to_string("docs/phase01-runtime-safety-hooks-core.md")
        .expect("phase01 runtime safety hooks core doc should exist");

    assert!(doc.contains("# Phase 01 Runtime Safety Hooks Core Closure"));
    assert!(doc.contains("`94`"));
    assert!(doc.contains("`95`"));
    assert!(doc.contains("`96`"));
    assert!(doc.contains("control_plane_ingress_fairness"));
    assert!(doc.contains("fairness_starvation"));
    assert!(doc.contains("isolation_pool_contract"));
    assert!(doc.contains("isolation_pool_saturation"));
    assert!(doc.contains("runtime_budget_contract"));
    assert!(doc.contains("budget_invariant_metrics"));
    assert!(doc.contains("scripts/phase01-runtime-safety-hooks-core-check.sh"));
}

use std::fs;

#[test]
fn phase03_release_gate_doc_covers_workflow_gate_and_blocking_drill() {
    let doc = fs::read_to_string("docs/phase03-release-gate-workflow.md")
        .expect("phase03 release gate workflow doc should exist");

    assert!(doc.contains("# Phase 03 Release Gate Workflow"));
    assert!(doc.contains(".github/workflows/phase03-release-gate.yml"));
    assert!(doc.contains("phase03-release-gate"));
    assert!(doc.contains("scripts/phase03-budget-gate-load.sh"));
    assert!(doc.contains("scripts/phase03-release-gate-review.sh"));
    assert!(doc.contains("PHASE03_BUDGET_HARD_LIMIT_MIB=256"));
    assert!(doc.contains("PHASE03_REVIEW_SKIP_GATE_RUN=1"));
    assert!(doc.contains("phase03-release-gate-review"));
    assert!(doc.contains("docs/reviews/phase03-release-gate-review.md"));
    assert!(doc.contains("release-candidate"));
    assert!(doc.contains("needs: release-gate"));
    assert!(doc.contains("phase03-release-gate-failure-traces"));
    assert!(doc.contains("bash scripts/phase03-release-gate-block-drill.sh"));
    assert!(doc.contains("PHASE03_BUDGET_HARD_LIMIT_MIB=1"));
}

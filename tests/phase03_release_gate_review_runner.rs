use std::fs;

#[test]
fn phase03_release_gate_review_runner_generates_review_after_budget_gate() {
    let script = fs::read_to_string("scripts/phase03-release-gate-review.sh")
        .expect("phase03 release gate review runner should exist");

    assert!(script.contains("PHASE03_REVIEW_SKIP_GATE_RUN"));
    assert!(script.contains("PHASE03_BUDGET_REPORT_PATH"));
    assert!(script.contains("PHASE03_REVIEW_REPORT_PATH"));
    assert!(script.contains("PHASE03_REVIEW_ENGINEERING_REVIEWER"));
    assert!(script.contains("PHASE03_REVIEW_OPS_REVIEWER"));
    assert!(script.contains("scripts/phase03-budget-gate-load.sh"));
    assert!(script.contains("FAIL"));
    assert!(script.contains("Phase 03 Release Gate Review Record"));
}

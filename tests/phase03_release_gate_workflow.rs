use std::fs;

#[test]
fn phase03_release_gate_workflow_runs_budget_check_and_blocks_release_on_failure() {
    let workflow = fs::read_to_string(".github/workflows/phase03-release-gate.yml")
        .expect("phase03 release gate workflow should exist");

    assert!(workflow.contains("name: phase03-release-gate"));
    assert!(workflow.contains("push:"));
    assert!(workflow.contains("workflow_dispatch:"));

    assert!(workflow.contains("release-gate:"));
    assert!(workflow.contains("scripts/phase03-budget-gate-load.sh"));
    assert!(workflow.contains("PHASE03_BUDGET_SCALE=1"));
    assert!(workflow.contains("PHASE03_BUDGET_HARD_LIMIT_MIB=256"));
    assert!(workflow.contains("phase03-budget-gate-report.md"));
    assert!(workflow.contains("scripts/phase03-release-gate-review.sh"));
    assert!(workflow.contains("PHASE03_REVIEW_SKIP_GATE_RUN=1"));
    assert!(workflow.contains("phase03-release-gate-review.md"));
    assert!(workflow.contains("phase03-release-gate-review"));
    assert!(workflow.contains("actions/upload-artifact@v4"));
    assert!(workflow.contains("phase03-release-gate-failure-traces"));
    assert!(workflow.contains("retention-days: 14"));

    assert!(workflow.contains("release-candidate:"));
    assert!(workflow.contains("needs: release-gate"));
    assert!(workflow.contains("needs.release-gate.result == 'success'"));
}

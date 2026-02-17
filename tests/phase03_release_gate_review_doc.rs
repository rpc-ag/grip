use std::fs;

#[test]
fn phase03_release_gate_review_doc_covers_review_contract_and_record() {
    let workflow_doc = fs::read_to_string("docs/phase03-release-gate-workflow.md")
        .expect("phase03 release gate workflow doc should exist");
    let review_record = fs::read_to_string("docs/reviews/phase03-release-gate-review.md")
        .expect("phase03 release gate review record should exist");

    assert!(workflow_doc.contains("# Phase 03 Release Gate Workflow"));
    assert!(workflow_doc.contains("scripts/phase03-release-gate-review.sh"));
    assert!(workflow_doc.contains("PHASE03_REVIEW_ENGINEERING_REVIEWER"));
    assert!(workflow_doc.contains("PHASE03_REVIEW_OPS_REVIEWER"));
    assert!(workflow_doc.contains("phase03-release-gate-review.md"));
    assert!(workflow_doc.contains("docs/reviews/phase03-release-gate-review.md"));
    assert!(workflow_doc.contains("engineering + ops approval"));

    assert!(review_record.contains("# Phase 03 Release Gate Review Record"));
    assert!(review_record.contains("Date: 2026-02-16"));
    assert!(review_record.contains("## Engineering review"));
    assert!(review_record.contains("Reviewer: engineering-oncall"));
    assert!(review_record.contains("Status: approved"));
    assert!(review_record.contains("## Ops review"));
    assert!(review_record.contains("Reviewer: ops-oncall"));
}

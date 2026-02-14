use std::fs;

#[test]
fn phase03_budget_gate_load_doc_covers_runner_and_budget_report_contract() {
    let doc = fs::read_to_string("docs/phase03-budget-gate-load.md")
        .expect("phase03 budget gate load doc should exist");

    assert!(doc.contains("# Phase 03 Budget Gate Load Scenarios"));
    assert!(doc.contains("scripts/phase03-budget-gate-load.sh"));
    assert!(doc.contains("ci-artifacts/phase03-budget/phase03-budget-gate-report.md"));
    assert!(doc.contains("PHASE03_BUDGET_SCALE"));
    assert!(doc.contains("PHASE03_BUDGET_HARD_LIMIT_MIB"));
    assert!(doc.contains("PHASE03_BUDGET_REPORT_PATH"));
    assert!(doc.contains("stream open p99 `<= 150ms`"));
    assert!(doc.contains("frame decode p99 `<= 8ms`"));
    assert!(doc.contains("persistence commit p99 `<= 30ms`"));
    assert!(doc.contains("replay first-byte p99 `<= 200ms`"));
    assert!(doc.contains("memory peak ratio `<= 0.70`"));
}

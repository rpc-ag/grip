use std::fs;

#[test]
fn phase04_slo_gate_workflow_doc_covers_workflow_gate_and_blocking_drill() {
    let doc = fs::read_to_string("docs/phase04-slo-gate-automation.md")
        .expect("phase04 slo gate automation doc should exist");

    assert!(doc.contains(".github/workflows/phase04-slo-gate.yml"));
    assert!(doc.contains("phase04-slo-gate"));
    assert!(doc.contains("bash scripts/phase04-slo-gate-check.sh"));
    assert!(doc.contains("phase04-slo-gate-failure-traces"));
    assert!(doc.contains("needs: release-gate"));
    assert!(doc.contains("bash scripts/phase04-slo-gate-block-drill.sh"));
    assert!(doc.contains("PHASE04_LATENCY_P99_MAX_MS=10"));
}

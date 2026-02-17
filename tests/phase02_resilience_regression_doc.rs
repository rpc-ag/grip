use std::fs;

#[test]
fn phase02_resilience_regression_doc_covers_phase02_reliability_and_conformance_tasks() {
    let doc = fs::read_to_string("docs/phase02-resilience-regression-tests.md")
        .expect("phase02 resilience/regression doc should exist");

    assert!(doc.contains("# Phase 02 Resilience and Regression Test Closure"));
    assert!(doc.contains("packet-loss simulation tests"));
    assert!(doc.contains("reconnect-storm tests"));
    assert!(doc.contains("persistence crash-recovery and replay correctness tests"));
    assert!(doc.contains("memory-bound replay tests"));
    assert!(doc.contains("allocator-churn regression tests"));
    assert!(doc.contains("`rkyv` compatibility/validation tests"));
    assert!(doc.contains("deterministic golden-trace conformance tests"));
    assert!(doc.contains("scripts/phase02-resilience-regression-check.sh"));
}

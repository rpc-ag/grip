use std::fs;

#[test]
fn phase04_prolonged_adversarial_gates_doc_covers_performance_and_security_thresholds() {
    let doc = fs::read_to_string("docs/phase04-prolonged-adversarial-gates.md")
        .expect("phase04 prolonged adversarial gates doc should exist");

    assert!(doc.contains("# Phase 04 Prolonged Adversarial and Failure-Injection Gates"));
    assert!(doc.contains("src/domain/prolonged_adversarial_gate.rs"));
    assert!(doc.contains("src/domain/chaos_suite.rs"));
    assert!(doc.contains("minimum campaign duration"));
    assert!(doc.contains("failure-injection pass rate"));
    assert!(doc.contains("control-plane p99 latency"));
    assert!(doc.contains("unauthorized bypass count"));
    assert!(doc.contains("sandbox escape count"));
    assert!(doc.contains("runtime panic count"));
    assert!(doc.contains("phase04-prolonged-adversarial-gates-report.md"));
    assert!(doc.contains("scripts/phase04-prolonged-adversarial-gates-check.sh"));
}

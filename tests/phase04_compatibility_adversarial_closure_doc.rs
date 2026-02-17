use std::fs;

#[test]
fn phase04_compatibility_adversarial_closure_doc_covers_items_22_23_and_runners() {
    let doc = fs::read_to_string("docs/phase04-compatibility-adversarial-closure.md")
        .expect("phase04 compatibility/adversarial closure doc should exist");

    assert!(doc.contains("# Phase 04 Compatibility + Adversarial Gate Closure"));
    assert!(doc.contains("`22`"));
    assert!(doc.contains("`23`"));
    assert!(doc.contains("src/domain/compatibility_profile.rs"));
    assert!(doc.contains("src/domain/compatibility_report.rs"));
    assert!(doc.contains("src/domain/chaos_suite.rs"));
    assert!(doc.contains("src/domain/prolonged_adversarial_gate.rs"));
    assert!(doc.contains("phase04_platform_compatibility_report"));
    assert!(doc.contains("phase04_platform_compatibility_report_runner"));
    assert!(doc.contains("phase04_prolonged_adversarial_gates"));
    assert!(doc.contains("phase04_prolonged_adversarial_gates_runner"));
    assert!(doc.contains("scripts/phase04-platform-compatibility-report-check.sh"));
    assert!(doc.contains("scripts/phase04-prolonged-adversarial-gates-check.sh"));
    assert!(doc.contains("scripts/phase04-compatibility-adversarial-check.sh"));
}

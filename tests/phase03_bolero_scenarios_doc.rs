use std::fs;

#[test]
fn phase03_bolero_doc_covers_targets_seeded_repro_and_reduction() {
    let doc = fs::read_to_string("docs/phase03-bolero-scenarios.md")
        .expect("phase03 bolero scenarios doc should exist");

    assert!(doc.contains("# Phase 03 Bolero Scenario Corpus"));
    assert!(doc.contains("phase03_bolero_scenarios"));
    assert!(doc.contains("phase03_bolero_state_scenarios"));
    assert!(doc.contains("tests/phase03_bolero_scenarios/corpus/seed-basic"));
    assert!(doc.contains("tests/phase03_bolero_state_scenarios/corpus/seed-basic"));
    assert!(doc.contains("scripts/phase03-bolero-scenarios.sh"));
    assert!(doc.contains("BOLERO_ENGINE=random"));
    assert!(doc.contains("BOLERO_RUNS=256"));
    assert!(doc.contains("BOLERO_SEED=20260214"));
    assert!(doc.contains("TOOLCHAIN=nightly"));
    assert!(doc.contains("cargo bolero reduce <target> --engine random"));
}

use std::fs;

#[test]
fn phase03_fuzz_property_ownership_doc_defines_scope_ownership_triage_and_regression() {
    let doc = fs::read_to_string("docs/phase03-fuzz-property-ownership.md")
        .expect("phase03 fuzz/property ownership doc should exist");

    assert!(doc.contains("# Phase 03 Fuzz/Property Ownership, Triage, and Regression Policy"));
    assert!(doc.contains("tests/protocol_state_invariants_proptest.rs"));
    assert!(doc.contains("scripts/phase03-nightly-parser-fuzz.sh"));
    assert!(doc.contains("scripts/phase03-bolero-scenarios.sh"));
    assert!(doc.contains(".github/workflows/phase03-property-fuzz-jobs.yml"));
    assert!(doc.contains("## Ownership model"));
    assert!(doc.contains("## Triage policy"));
    assert!(doc.contains("deterministic_bug"));
    assert!(doc.contains("flaky_harness"));
    assert!(doc.contains("infra_failure"));
    assert!(doc.contains("## Regression policy"));
    assert!(doc.contains("Every `deterministic_bug` must land with a permanent regression test"));
    assert!(doc.contains("docs/phase03-property-fuzz-jobs.md"));
}

#[test]
fn contributing_references_phase03_fuzz_property_ownership_policy() {
    let contributing =
        fs::read_to_string("CONTRIBUTING.md").expect("contributing doc should exist");

    assert!(contributing.contains("docs/phase03-fuzz-property-ownership.md"));
}

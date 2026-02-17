use std::fs;

#[test]
fn phase04_governance_reliability_closure_doc_covers_items_19_20_26_and_runner() {
    let doc = fs::read_to_string("docs/phase04-governance-reliability-closure.md")
        .expect("phase04 governance + reliability closure doc should exist");

    assert!(doc.contains("# Phase 04 Governance + Reliability DoD Closure"));
    assert!(doc.contains("`19`"));
    assert!(doc.contains("`20`"));
    assert!(doc.contains("`26`"));
    assert!(doc.contains("src/domain/region_registry.rs"));
    assert!(doc.contains("src/domain/weighted_routing.rs"));
    assert!(doc.contains("src/domain/token_governance.rs"));
    assert!(doc.contains("src/domain/compliance_export.rs"));
    assert!(doc.contains("src/domain/consistency_contract.rs"));
    assert!(doc.contains("phase04_scoped_token_governance"));
    assert!(doc.contains("phase04_compliance_export_surfaces"));
    assert!(doc.contains("phase04_consistency_contract_validation"));
    assert!(doc.contains("scripts/phase04-governance-reliability-check.sh"));
}

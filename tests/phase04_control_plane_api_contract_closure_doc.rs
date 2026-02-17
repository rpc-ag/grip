use std::fs;

#[test]
fn phase04_control_plane_api_contract_closure_doc_covers_items_25_and_28_and_runner() {
    let doc = fs::read_to_string("docs/phase04-control-plane-api-contract-closure.md")
        .expect("phase04 control-plane api contract closure doc should exist");

    assert!(doc.contains("# Phase 04 Control-Plane API Contract Closure"));
    assert!(doc.contains("`25`"));
    assert!(doc.contains("`28`"));
    assert!(doc.contains("src/control_api/mod.rs"));
    assert!(doc.contains("src/domain/control_plane_idempotency.rs"));
    assert!(doc.contains("docs/mvp-error-taxonomy.md"));
    assert!(doc.contains("control_api"));
    assert!(doc.contains("control_api_contract"));
    assert!(doc.contains("phase04_control_plane_idempotency"));
    assert!(doc.contains("error_taxonomy"));
    assert!(doc.contains("error_taxonomy_doc"));
    assert!(doc.contains("scripts/phase04-control-plane-api-contract-check.sh"));
}

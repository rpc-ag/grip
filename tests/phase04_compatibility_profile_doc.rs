use std::fs;

#[test]
fn phase04_compatibility_profile_doc_covers_tier1_scope_and_known_deltas() {
    let doc = fs::read_to_string("docs/phase04-compatibility-profile.md")
        .expect("phase04 compatibility profile doc should exist");

    assert!(doc.contains("# Phase 04 Compatibility Profile (Tier-1)"));
    assert!(doc.contains("`login`"));
    assert!(doc.contains("`http`"));
    assert!(doc.contains("`tcp`"));
    assert!(doc.contains("`status`"));
    assert!(doc.contains("`logout`"));
    assert!(doc.contains("`POST /v1/tunnels`"));
    assert!(doc.contains("`GET /v1/tunnels`"));
    assert!(doc.contains("`DELETE /v1/tunnels/:tunnel_id`"));
    assert!(doc.contains("token lifecycle"));
    assert!(doc.contains("status-default-output-mode"));
    assert!(doc.contains("token-lifecycle-api-surface"));
    assert!(doc.contains("custom-domain-binding-flow"));
    assert!(doc.contains("100% pass on P0 compatibility scenarios"));
    assert!(doc.contains(">=98% pass across the full Tier-1 matrix"));
    assert!(doc.contains("CompatibilityProfile::tier1_v1"));
    assert!(doc.contains("CompatibilityProfile::evaluate_tier1_gate"));
    assert!(doc.contains(
        "cargo test --test phase04_compatibility_profile --test phase04_compatibility_profile_doc -- --test-threads=1"
    ));
}

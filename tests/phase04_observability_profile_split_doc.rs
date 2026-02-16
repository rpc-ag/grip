use std::fs;

#[test]
fn phase04_observability_profile_split_doc_covers_profile_policy_and_verification() {
    let doc = fs::read_to_string("docs/phase04-observability-profile-split.md")
        .expect("phase04 observability profile split doc should exist");

    assert!(doc.contains("# Phase 04 Observability Profile Split"));
    assert!(doc.contains("production"));
    assert!(doc.contains("JSON"));
    assert!(doc.contains("local"));
    assert!(doc.contains("pretty"));
    assert!(doc.contains("GRIP_ENABLE_TOKIO_CONSOLE"));
    assert!(doc.contains("debug"));
    assert!(doc.contains("console_subscriber"));
    assert!(doc.contains("src/runtime/observability.rs"));
    assert!(doc.contains("scripts/phase04-observability-profile-split-check.sh"));
    assert!(doc.contains("phase04-observability-profile-split.md"));
    assert!(doc.contains(
        "cargo test --test phase04_observability_profile_split --test phase04_observability_profile_split_runner --test phase04_observability_profile_split_doc -- --test-threads=1"
    ));
    assert!(doc.contains("bash scripts/phase04-observability-profile-split-check.sh"));
}

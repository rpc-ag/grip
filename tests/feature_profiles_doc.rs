use std::fs;

#[test]
fn feature_profiles_doc_covers_resolution_and_runtime_contract() {
    let doc = fs::read_to_string("docs/feature-profiles.md")
        .expect("feature profiles doc should exist");

    assert!(doc.contains("# Feature Profiles and Runtime Behavior (MVP)"));

    assert!(doc.contains("--profile <PROFILE>"));
    assert!(doc.contains("GRIP_PROFILE"));
    assert!(doc.contains("grip.toml"));
    assert!(doc.contains("GRIP_CONFIG_PATH"));
    assert!(doc.contains("Fallback default: `production`"));

    for profile in ["`production`", "`debug`", "`chaos`", "`introspection`"] {
        assert!(
            doc.contains(profile),
            "doc should mention supported profile {profile}"
        );
    }

    assert!(doc.contains("Default"));
    assert!(doc.contains("Opt-in"));
    assert!(doc.contains("grip status"));
    assert!(doc.contains("--live"));
    assert!(doc.contains("MVP implementation status"));
}

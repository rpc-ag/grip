use std::fs;

#[test]
fn phase04_hook_lifecycle_doc_covers_versioned_hooks_and_timeout_policy() {
    let doc = fs::read_to_string("docs/phase04-hook-lifecycle.md")
        .expect("phase04 hook lifecycle doc should exist");

    assert!(doc.contains("# Phase 04 Versioned Hook Lifecycle"));
    assert!(doc.contains("grip.extensibility.hook_lifecycle"));
    assert!(doc.contains("v1.0"));
    assert!(doc.contains("pre_auth"));
    assert!(doc.contains("post_auth"));
    assert!(doc.contains("policy_eval"));
    assert!(doc.contains("endpoint_lifecycle"));
    assert!(doc.contains("policy_eval <= 250ms"));
    assert!(doc.contains("other hooks <= 1s"));
    assert!(doc.contains("src/domain/hook_lifecycle.rs"));
    assert!(doc.contains("scripts/phase04-hook-lifecycle-check.sh"));
    assert!(doc.contains("phase04-hook-lifecycle-spec.json"));
    assert!(doc.contains("phase04-hook-lifecycle-summary.md"));
    assert!(doc.contains(
        "cargo test --test phase04_hook_lifecycle --test phase04_hook_lifecycle_runner --test phase04_hook_lifecycle_doc -- --test-threads=1"
    ));
    assert!(doc.contains("bash scripts/phase04-hook-lifecycle-check.sh"));
}

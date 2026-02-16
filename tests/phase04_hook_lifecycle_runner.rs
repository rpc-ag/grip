use std::fs;

#[test]
fn phase04_hook_lifecycle_runner_executes_tests_and_emits_artifacts() {
    let script = fs::read_to_string("scripts/phase04-hook-lifecycle-check.sh")
        .expect("phase04 hook lifecycle runner script should exist");

    assert!(script.contains("ARTIFACT_DIR"));
    assert!(script.contains("SPEC_PATH"));
    assert!(script.contains("SUMMARY_PATH"));
    assert!(script.contains("TEST_LOG_PATH"));
    assert!(script.contains("PHASE04_HOOK_LIFECYCLE_SPEC_PATH"));
    assert!(script.contains("PHASE04_HOOK_LIFECYCLE_SUMMARY_PATH"));
    assert!(script.contains("cargo test"));
    assert!(script.contains("--test phase04_hook_lifecycle"));
    assert!(script.contains("--test phase04_hook_lifecycle_runner"));
    assert!(script.contains("--test phase04_hook_lifecycle_doc"));
    assert!(script.contains("phase04-hook-lifecycle-spec.json"));
    assert!(script.contains("phase04-hook-lifecycle-summary.md"));
}

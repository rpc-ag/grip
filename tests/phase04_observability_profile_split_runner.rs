use std::fs;

#[test]
fn phase04_observability_profile_split_runner_executes_tests_and_writes_report() {
    let script = fs::read_to_string("scripts/phase04-observability-profile-split-check.sh")
        .expect("phase04 observability profile split runner script should exist");

    assert!(script.contains("ARTIFACT_DIR"));
    assert!(script.contains("REPORT_PATH"));
    assert!(script.contains("TEST_LOG_PATH"));
    assert!(script.contains("PHASE04_OBSERVABILITY_PROFILE_REPORT_PATH"));
    assert!(script.contains("cargo test"));
    assert!(script.contains("--test phase04_observability_profile_split"));
    assert!(script.contains("--test phase04_observability_profile_split_runner"));
    assert!(script.contains("--test phase04_observability_profile_split_doc"));
    assert!(script.contains("phase04-observability-profile-split.md"));
    assert!(script.contains("cat \"${REPORT_PATH}\""));
}

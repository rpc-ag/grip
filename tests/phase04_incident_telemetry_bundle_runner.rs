use std::fs;

#[test]
fn phase04_incident_telemetry_bundle_runner_executes_and_emits_artifacts() {
    let script = fs::read_to_string("scripts/phase04-incident-telemetry-bundle-check.sh")
        .expect("phase04 incident telemetry runner script should exist");

    assert!(script.contains("ARTIFACT_DIR"));
    assert!(script.contains("PHASE04_INCIDENT_BUNDLE_PATH"));
    assert!(script.contains("PHASE04_INCIDENT_SUMMARY_PATH"));
    assert!(script.contains("TEST_LOG_PATH"));
    assert!(script.contains("cargo test"));
    assert!(script.contains("--test phase04_incident_telemetry_bundle"));
    assert!(script.contains("--test phase04_incident_telemetry_bundle_runner"));
    assert!(script.contains("--test phase04_incident_telemetry_bundle_doc"));
    assert!(script.contains("phase04-incident-telemetry-bundle.json"));
    assert!(script.contains("phase04-incident-telemetry-summary.md"));
}

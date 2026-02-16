use std::fs;

#[test]
fn phase04_incident_telemetry_bundle_doc_covers_schema_reproducibility_and_runner() {
    let doc = fs::read_to_string("docs/phase04-incident-telemetry-bundles.md")
        .expect("phase04 incident telemetry bundle doc should exist");

    assert!(doc.contains("# Phase 04 Incident Telemetry Bundles"));
    assert!(doc.contains("grip.incident.telemetry_bundle"));
    assert!(doc.contains("v1.0"));
    assert!(doc.contains("postmortem reproducibility"));
    assert!(doc.contains("bundle_sha256"));
    assert!(doc.contains("src/domain/incident_telemetry_bundle.rs"));
    assert!(doc.contains("scripts/phase04-incident-telemetry-bundle-check.sh"));
    assert!(doc.contains("phase04-incident-telemetry-bundle.json"));
    assert!(doc.contains("phase04-incident-telemetry-summary.md"));
    assert!(doc.contains(
        "cargo test --test phase04_incident_telemetry_bundle --test phase04_incident_telemetry_bundle_runner --test phase04_incident_telemetry_bundle_doc -- --test-threads=1"
    ));
}

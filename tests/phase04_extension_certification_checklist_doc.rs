use std::fs;

#[test]
fn phase04_extension_certification_doc_covers_security_latency_and_resource_profile_checklist() {
    let doc = fs::read_to_string("docs/phase04-extension-certification-checklist.md")
        .expect("phase04 extension certification checklist doc should exist");

    assert!(doc.contains("# Phase 04 Extension Certification Checklist"));
    assert!(doc.contains("grip.extensibility.certification_report"));
    assert!(doc.contains("v1.0"));
    assert!(doc.contains("security"));
    assert!(doc.contains("latency"));
    assert!(doc.contains("resource profile"));
    assert!(doc.contains("signed package"));
    assert!(doc.contains("deny-by-default network egress"));
    assert!(doc.contains("policy_eval <= 250ms"));
    assert!(doc.contains("other hooks <= 1s"));
    assert!(doc.contains("cpu <= 20%"));
    assert!(doc.contains("memory <= 128 MiB"));
    assert!(doc.contains("src/domain/extension_certification.rs"));
    assert!(doc.contains("scripts/phase04-extension-certification-check.sh"));
    assert!(doc.contains("phase04-extension-certification-report.json"));
    assert!(doc.contains("phase04-extension-certification-summary.md"));
    assert!(doc.contains(
        "cargo test --test phase04_extension_certification_checklist --test phase04_extension_certification_checklist_runner --test phase04_extension_certification_checklist_doc -- --test-threads=1"
    ));
    assert!(doc.contains("bash scripts/phase04-extension-certification-check.sh"));
}

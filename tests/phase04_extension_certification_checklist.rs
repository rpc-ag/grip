use grip::domain::extension_certification::{
    render_extension_certification_summary_markdown, CertificationArea,
    ExtensionCertificationEvidence, ExtensionCertificationFormat,
};
use grip::domain::extension_process_boundary::ExtensionProcessBoundaryFormat;
use std::env;
use std::fs;
use std::path::PathBuf;

#[test]
fn phase04_extension_certification_checklist_generates_report_for_security_latency_and_resource_profile(
) {
    let contract = ExtensionProcessBoundaryFormat::default_contract();
    let evidence = ExtensionCertificationEvidence::default();
    let report =
        ExtensionCertificationFormat::evaluate("policy-gateway", "1.2.3", &contract, &evidence)
            .expect("certification report");
    ExtensionCertificationFormat::verify_report(&report).expect("verify certification report");

    assert!(report.certified);
    assert!(report
        .checks
        .iter()
        .any(|check| check.area == CertificationArea::Security));
    assert!(report
        .checks
        .iter()
        .any(|check| check.area == CertificationArea::Latency));
    assert!(report
        .checks
        .iter()
        .any(|check| check.area == CertificationArea::ResourceProfile));

    let json = ExtensionCertificationFormat::export_to_json(&report).expect("export report");
    let imported = ExtensionCertificationFormat::import_from_json(&json).expect("import report");
    assert_eq!(imported, report);

    let report_path = env_path(
        "PHASE04_EXTENSION_CERT_REPORT_PATH",
        "ci-artifacts/phase04-extension-certification/phase04-extension-certification-report.json",
    );
    let summary_path = env_path(
        "PHASE04_EXTENSION_CERT_SUMMARY_PATH",
        "ci-artifacts/phase04-extension-certification/phase04-extension-certification-summary.md",
    );
    if let Some(parent) = report_path.parent() {
        fs::create_dir_all(parent).expect("create extension certification artifact directory");
    }

    fs::write(&report_path, &json).expect("write extension certification report");
    fs::write(
        &summary_path,
        render_extension_certification_summary_markdown(&report),
    )
    .expect("write extension certification summary");

    let json_contents =
        fs::read_to_string(&report_path).expect("read extension certification report");
    assert!(json_contents.contains("\"format_kind\": \"grip.extensibility.certification_report\""));
    assert!(json_contents.contains("\"schema_version\": \"v1.0\""));
    assert!(json_contents.contains("\"extension_name\": \"policy-gateway\""));
    assert!(json_contents.contains("\"certified\": true"));
    assert!(json_contents.contains("\"security.signed_package\""));
    assert!(json_contents.contains("\"latency.policy_eval_p99\""));
    assert!(json_contents.contains("\"resource.memory_peak\""));
}

#[test]
fn extension_certification_checklist_fails_when_security_or_budget_violations_exist() {
    let contract = ExtensionProcessBoundaryFormat::default_contract();
    let evidence = ExtensionCertificationEvidence {
        signed_package: false,
        deny_network_egress_enabled: false,
        policy_eval_p99_ms: 400,
        hook_p99_ms: 1500,
        peak_cpu_percent: 42,
        peak_memory_mib: 192,
        timeout_kill_enforced: false,
        ..ExtensionCertificationEvidence::default()
    };

    let report =
        ExtensionCertificationFormat::evaluate("policy-gateway", "1.2.3", &contract, &evidence)
            .expect("certification report");
    assert!(!report.certified);

    let failed_check_ids = report
        .checks
        .iter()
        .filter(|check| !check.passed)
        .map(|check| check.check_id.as_str())
        .collect::<Vec<_>>();
    assert!(failed_check_ids.contains(&"security.signed_package"));
    assert!(failed_check_ids.contains(&"security.deny_network_egress"));
    assert!(failed_check_ids.contains(&"latency.policy_eval_p99"));
    assert!(failed_check_ids.contains(&"latency.hook_p99"));
    assert!(failed_check_ids.contains(&"resource.cpu_peak"));
    assert!(failed_check_ids.contains(&"resource.memory_peak"));
    assert!(failed_check_ids.contains(&"resource.kill_on_timeout"));
}

#[test]
fn extension_certification_checklist_requires_semver_extension_version() {
    let contract = ExtensionProcessBoundaryFormat::default_contract();
    let evidence = ExtensionCertificationEvidence::default();

    let result =
        ExtensionCertificationFormat::evaluate("policy-gateway", "1.2", &contract, &evidence);
    assert!(result.is_err());
}

fn env_path(name: &str, default: &str) -> PathBuf {
    env::var(name)
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(default))
}

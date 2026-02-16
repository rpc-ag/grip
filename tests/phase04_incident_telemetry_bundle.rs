use grip::domain::incident_telemetry_bundle::{
    render_incident_bundle_summary_markdown, IncidentArtifact, IncidentTelemetryBundleDraft,
    IncidentTelemetryBundleError, IncidentTelemetryBundleFormat, IncidentTelemetrySignal,
    IncidentTimelineEvent,
};
use sha2::{Digest, Sha256};
use std::env;
use std::fs;
use std::path::PathBuf;

#[test]
fn phase04_incident_telemetry_bundle_standardizes_bundle_and_writes_artifacts() {
    let draft = sample_draft();
    let bundle = IncidentTelemetryBundleFormat::build_bundle(draft).expect("bundle");
    IncidentTelemetryBundleFormat::verify_bundle(&bundle).expect("bundle verify");

    assert_eq!(bundle.format_kind, "grip.incident.telemetry_bundle");
    assert_eq!(bundle.schema_version, "v1.0");
    assert_eq!(bundle.telemetry[0].signal_name, "error_rate_bps");
    assert_eq!(bundle.artifacts[0].logical_name, "budget_alarm_report");

    let json = IncidentTelemetryBundleFormat::export_to_json(&bundle).expect("export json");
    let imported = IncidentTelemetryBundleFormat::import_from_json(&json).expect("import json");
    assert_eq!(imported, bundle);

    let bundle_path = env_path(
        "PHASE04_INCIDENT_BUNDLE_PATH",
        "ci-artifacts/phase04-incident-telemetry/phase04-incident-telemetry-bundle.json",
    );
    let summary_path = env_path(
        "PHASE04_INCIDENT_SUMMARY_PATH",
        "ci-artifacts/phase04-incident-telemetry/phase04-incident-telemetry-summary.md",
    );
    if let Some(parent) = bundle_path.parent() {
        fs::create_dir_all(parent).expect("create bundle parent");
    }
    if let Some(parent) = summary_path.parent() {
        fs::create_dir_all(parent).expect("create summary parent");
    }

    fs::write(&bundle_path, &json).expect("write bundle json");
    fs::write(
        &summary_path,
        render_incident_bundle_summary_markdown(&bundle),
    )
    .expect("write summary markdown");

    let bundle_contents = fs::read_to_string(&bundle_path).expect("read bundle");
    assert!(bundle_contents.contains("\"format_kind\": \"grip.incident.telemetry_bundle\""));
    assert!(bundle_contents.contains("\"schema_version\": \"v1.0\""));
    assert!(bundle_contents.contains("\"bundle_sha256\":"));
}

#[test]
fn incident_telemetry_bundle_detects_payload_mutation() {
    let draft = sample_draft();
    let mut bundle = IncidentTelemetryBundleFormat::build_bundle(draft).expect("bundle");
    bundle.telemetry[0].value = "9999".to_string();

    let verification = IncidentTelemetryBundleFormat::verify_bundle(&bundle);
    assert!(matches!(
        verification,
        Err(IncidentTelemetryBundleError::BundleHashMismatch { .. })
    ));
}

#[test]
fn incident_telemetry_bundle_rejects_invalid_digests_and_duplicate_artifacts() {
    assert!(matches!(
        IncidentArtifact::new("trace", "logs/trace.log", "not-a-digest", 128),
        Err(IncidentTelemetryBundleError::InvalidArtifactDigest)
    ));

    let duplicate_artifact = IncidentArtifact::new(
        "slo_report",
        "reports/slo.md",
        sha256_hex("slo-report"),
        128,
    )
    .expect("artifact");
    let duplicate_artifact_2 = IncidentArtifact::new(
        "chaos_report",
        "reports/slo.md",
        sha256_hex("chaos-report"),
        256,
    )
    .expect("artifact");

    let draft = IncidentTelemetryBundleDraft {
        incident_id: "INC-2026-02-16-009".to_string(),
        generated_at_unix_secs: 1_800_000_100,
        profile: "production".to_string(),
        source_commit: "abcdef123456".to_string(),
        telemetry: vec![
            IncidentTelemetrySignal::new("latency_p99_ms", "220", "ms", "slo_gate")
                .expect("signal"),
        ],
        timeline: vec![IncidentTimelineEvent::new(
            1_800_000_000,
            "detect",
            "slo gate breach detected",
        )
        .expect("timeline")],
        artifacts: vec![duplicate_artifact, duplicate_artifact_2],
    };

    let result = IncidentTelemetryBundleFormat::build_bundle(draft);
    assert!(matches!(
        result,
        Err(IncidentTelemetryBundleError::DuplicateArtifactPath(_))
    ));
}

fn sample_draft() -> IncidentTelemetryBundleDraft {
    IncidentTelemetryBundleDraft {
        incident_id: "INC-2026-02-16-001".to_string(),
        generated_at_unix_secs: 1_800_000_000,
        profile: "production".to_string(),
        source_commit: "36fb3b67c96207e32ab3d849f4944e1c5b3710a0".to_string(),
        telemetry: vec![
            IncidentTelemetrySignal::new("latency_p99_ms", "220", "ms", "slo_gate")
                .expect("signal"),
            IncidentTelemetrySignal::new("error_rate_bps", "140", "bps", "slo_gate")
                .expect("signal"),
            IncidentTelemetrySignal::new("queue_saturation_bps", "9300", "bps", "budget_alarm")
                .expect("signal"),
        ],
        timeline: vec![
            IncidentTimelineEvent::new(1_800_000_120, "mitigate", "feature gate disabled")
                .expect("timeline"),
            IncidentTimelineEvent::new(
                1_800_000_000,
                "detect",
                "release gate blocked during deploy",
            )
            .expect("timeline"),
            IncidentTimelineEvent::new(
                1_800_000_240,
                "stabilize",
                "error-rate returned below budget",
            )
            .expect("timeline"),
        ],
        artifacts: vec![
            IncidentArtifact::new(
                "slo_gate_report",
                "reports/phase04-slo-gate-report.md",
                sha256_hex("phase04-slo-gate-report"),
                2048,
            )
            .expect("artifact"),
            IncidentArtifact::new(
                "chaos_suite_report",
                "reports/phase04-chaos-suite-report.md",
                sha256_hex("phase04-chaos-suite-report"),
                1800,
            )
            .expect("artifact"),
            IncidentArtifact::new(
                "budget_alarm_report",
                "reports/phase04-budget-alarms-report.md",
                sha256_hex("phase04-budget-alarm-report"),
                1900,
            )
            .expect("artifact"),
        ],
    }
}

fn sha256_hex(input: &str) -> String {
    format!("{:x}", Sha256::digest(input.as_bytes()))
}

fn env_path(name: &str, default: &str) -> PathBuf {
    env::var(name)
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(default))
}

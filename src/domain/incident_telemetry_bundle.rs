use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use thiserror::Error;

pub const INCIDENT_TELEMETRY_BUNDLE_KIND: &str = "grip.incident.telemetry_bundle";
pub const CURRENT_INCIDENT_TELEMETRY_BUNDLE_SCHEMA_VERSION: &str = "v1.0";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IncidentTelemetrySignal {
    pub signal_name: String,
    pub value: String,
    pub unit: String,
    pub source: String,
}

impl IncidentTelemetrySignal {
    pub fn new(
        signal_name: impl AsRef<str>,
        value: impl AsRef<str>,
        unit: impl AsRef<str>,
        source: impl AsRef<str>,
    ) -> Result<Self, IncidentTelemetryBundleError> {
        let signal_name = signal_name.as_ref().trim();
        if signal_name.is_empty() {
            return Err(IncidentTelemetryBundleError::InvalidSignalName);
        }
        let value = value.as_ref().trim();
        if value.is_empty() {
            return Err(IncidentTelemetryBundleError::InvalidSignalValue);
        }
        let unit = unit.as_ref().trim();
        if unit.is_empty() {
            return Err(IncidentTelemetryBundleError::InvalidSignalUnit);
        }
        let source = source.as_ref().trim();
        if source.is_empty() {
            return Err(IncidentTelemetryBundleError::InvalidSignalSource);
        }

        Ok(Self {
            signal_name: signal_name.to_string(),
            value: value.to_string(),
            unit: unit.to_string(),
            source: source.to_string(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IncidentTimelineEvent {
    pub unix_secs: u64,
    pub phase: String,
    pub detail: String,
}

impl IncidentTimelineEvent {
    pub fn new(
        unix_secs: u64,
        phase: impl AsRef<str>,
        detail: impl AsRef<str>,
    ) -> Result<Self, IncidentTelemetryBundleError> {
        if unix_secs == 0 {
            return Err(IncidentTelemetryBundleError::InvalidTimelineTimestamp);
        }
        let phase = phase.as_ref().trim();
        if phase.is_empty() {
            return Err(IncidentTelemetryBundleError::InvalidTimelinePhase);
        }
        let detail = detail.as_ref().trim();
        if detail.is_empty() {
            return Err(IncidentTelemetryBundleError::InvalidTimelineDetail);
        }

        Ok(Self {
            unix_secs,
            phase: phase.to_string(),
            detail: detail.to_string(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IncidentArtifact {
    pub logical_name: String,
    pub relative_path: String,
    pub sha256: String,
    pub size_bytes: u64,
}

impl IncidentArtifact {
    pub fn new(
        logical_name: impl AsRef<str>,
        relative_path: impl AsRef<str>,
        sha256: impl AsRef<str>,
        size_bytes: u64,
    ) -> Result<Self, IncidentTelemetryBundleError> {
        let logical_name = logical_name.as_ref().trim();
        if logical_name.is_empty() {
            return Err(IncidentTelemetryBundleError::InvalidArtifactLogicalName);
        }
        let relative_path = relative_path.as_ref().trim();
        if relative_path.is_empty() {
            return Err(IncidentTelemetryBundleError::InvalidArtifactPath);
        }
        let sha256 = sha256.as_ref().trim().to_ascii_lowercase();
        if !is_valid_sha256_hex(&sha256) {
            return Err(IncidentTelemetryBundleError::InvalidArtifactDigest);
        }
        if size_bytes == 0 {
            return Err(IncidentTelemetryBundleError::InvalidArtifactSize);
        }

        Ok(Self {
            logical_name: logical_name.to_string(),
            relative_path: relative_path.to_string(),
            sha256,
            size_bytes,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IncidentTelemetryBundleDraft {
    pub incident_id: String,
    pub generated_at_unix_secs: u64,
    pub profile: String,
    pub source_commit: String,
    pub telemetry: Vec<IncidentTelemetrySignal>,
    pub timeline: Vec<IncidentTimelineEvent>,
    pub artifacts: Vec<IncidentArtifact>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IncidentTelemetryBundle {
    pub format_kind: String,
    pub schema_version: String,
    pub incident_id: String,
    pub generated_at_unix_secs: u64,
    pub profile: String,
    pub source_commit: String,
    pub telemetry: Vec<IncidentTelemetrySignal>,
    pub timeline: Vec<IncidentTimelineEvent>,
    pub artifacts: Vec<IncidentArtifact>,
    pub bundle_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum IncidentTelemetryBundleError {
    #[error("signal name must be non-empty")]
    InvalidSignalName,
    #[error("signal value must be non-empty")]
    InvalidSignalValue,
    #[error("signal unit must be non-empty")]
    InvalidSignalUnit,
    #[error("signal source must be non-empty")]
    InvalidSignalSource,
    #[error("timeline unix timestamp must be > 0")]
    InvalidTimelineTimestamp,
    #[error("timeline phase must be non-empty")]
    InvalidTimelinePhase,
    #[error("timeline detail must be non-empty")]
    InvalidTimelineDetail,
    #[error("artifact logical name must be non-empty")]
    InvalidArtifactLogicalName,
    #[error("artifact relative path must be non-empty")]
    InvalidArtifactPath,
    #[error("artifact sha256 must be 64 lowercase hex characters")]
    InvalidArtifactDigest,
    #[error("artifact size bytes must be > 0")]
    InvalidArtifactSize,
    #[error("incident id must be non-empty")]
    InvalidIncidentId,
    #[error("generated timestamp must be > 0")]
    InvalidGeneratedAt,
    #[error("profile must be non-empty")]
    InvalidProfile,
    #[error("source commit must be non-empty")]
    InvalidSourceCommit,
    #[error("duplicate artifact logical name `{0}`")]
    DuplicateArtifactLogicalName(String),
    #[error("duplicate artifact relative path `{0}`")]
    DuplicateArtifactPath(String),
    #[error("bundle format kind must be `{expected}` (got `{actual}`)")]
    InvalidFormatKind {
        expected: &'static str,
        actual: String,
    },
    #[error("bundle schema version must be `{expected}` (got `{actual}`)")]
    UnsupportedSchemaVersion {
        expected: &'static str,
        actual: String,
    },
    #[error("bundle reproducibility hash mismatch: expected `{expected}`, actual `{actual}`")]
    BundleHashMismatch { expected: String, actual: String },
    #[error("failed to serialize incident telemetry bundle: {0}")]
    Serialization(String),
    #[error("failed to deserialize incident telemetry bundle: {0}")]
    Deserialization(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IncidentTelemetryBundleFormat;

impl IncidentTelemetryBundleFormat {
    pub fn build_bundle(
        mut draft: IncidentTelemetryBundleDraft,
    ) -> Result<IncidentTelemetryBundle, IncidentTelemetryBundleError> {
        validate_draft(&draft)?;
        sort_bundle_payload(
            &mut draft.telemetry,
            &mut draft.timeline,
            &mut draft.artifacts,
        );
        ensure_unique_artifacts(&draft.artifacts)?;

        let mut bundle = IncidentTelemetryBundle {
            format_kind: INCIDENT_TELEMETRY_BUNDLE_KIND.to_string(),
            schema_version: CURRENT_INCIDENT_TELEMETRY_BUNDLE_SCHEMA_VERSION.to_string(),
            incident_id: draft.incident_id.trim().to_string(),
            generated_at_unix_secs: draft.generated_at_unix_secs,
            profile: draft.profile.trim().to_string(),
            source_commit: draft.source_commit.trim().to_string(),
            telemetry: draft.telemetry,
            timeline: draft.timeline,
            artifacts: draft.artifacts,
            bundle_sha256: String::new(),
        };
        bundle.bundle_sha256 = compute_bundle_sha256(&bundle)?;

        Ok(bundle)
    }

    pub fn export_to_json(
        bundle: &IncidentTelemetryBundle,
    ) -> Result<String, IncidentTelemetryBundleError> {
        Self::verify_bundle(bundle)?;
        serde_json::to_string_pretty(bundle)
            .map_err(|error| IncidentTelemetryBundleError::Serialization(error.to_string()))
    }

    pub fn import_from_json(
        json: &str,
    ) -> Result<IncidentTelemetryBundle, IncidentTelemetryBundleError> {
        let bundle = serde_json::from_str::<IncidentTelemetryBundle>(json)
            .map_err(|error| IncidentTelemetryBundleError::Deserialization(error.to_string()))?;
        Self::verify_bundle(&bundle)?;
        Ok(bundle)
    }

    pub fn verify_bundle(
        bundle: &IncidentTelemetryBundle,
    ) -> Result<(), IncidentTelemetryBundleError> {
        if bundle.format_kind != INCIDENT_TELEMETRY_BUNDLE_KIND {
            return Err(IncidentTelemetryBundleError::InvalidFormatKind {
                expected: INCIDENT_TELEMETRY_BUNDLE_KIND,
                actual: bundle.format_kind.clone(),
            });
        }
        if bundle.schema_version != CURRENT_INCIDENT_TELEMETRY_BUNDLE_SCHEMA_VERSION {
            return Err(IncidentTelemetryBundleError::UnsupportedSchemaVersion {
                expected: CURRENT_INCIDENT_TELEMETRY_BUNDLE_SCHEMA_VERSION,
                actual: bundle.schema_version.clone(),
            });
        }

        validate_bundle_fields(bundle)?;
        ensure_unique_artifacts(&bundle.artifacts)?;

        let expected = compute_bundle_sha256(bundle)?;
        if bundle.bundle_sha256 != expected {
            return Err(IncidentTelemetryBundleError::BundleHashMismatch {
                expected,
                actual: bundle.bundle_sha256.clone(),
            });
        }

        Ok(())
    }
}

pub fn render_incident_bundle_summary_markdown(bundle: &IncidentTelemetryBundle) -> String {
    let mut markdown = String::new();
    markdown.push_str("# Phase 04 Incident Telemetry Bundle Summary\n\n");
    markdown.push_str(&format!(
        "- `incident_id`: `{}`\n- `schema_version`: `{}`\n- `profile`: `{}`\n- `source_commit`: `{}`\n- `bundle_sha256`: `{}`\n\n",
        bundle.incident_id,
        bundle.schema_version,
        bundle.profile,
        bundle.source_commit,
        bundle.bundle_sha256
    ));

    markdown.push_str("## Telemetry Signals\n\n");
    markdown.push_str("| Name | Value | Unit | Source |\n");
    markdown.push_str("| --- | --- | --- | --- |\n");
    for signal in &bundle.telemetry {
        markdown.push_str(&format!(
            "| `{}` | `{}` | `{}` | `{}` |\n",
            signal.signal_name, signal.value, signal.unit, signal.source
        ));
    }
    markdown.push('\n');

    markdown.push_str("## Artifact Manifest\n\n");
    markdown.push_str("| Logical Name | Relative Path | Size (bytes) | SHA-256 |\n");
    markdown.push_str("| --- | --- | ---: | --- |\n");
    for artifact in &bundle.artifacts {
        markdown.push_str(&format!(
            "| `{}` | `{}` | `{}` | `{}` |\n",
            artifact.logical_name, artifact.relative_path, artifact.size_bytes, artifact.sha256
        ));
    }
    markdown
}

fn validate_draft(
    draft: &IncidentTelemetryBundleDraft,
) -> Result<(), IncidentTelemetryBundleError> {
    if draft.incident_id.trim().is_empty() {
        return Err(IncidentTelemetryBundleError::InvalidIncidentId);
    }
    if draft.generated_at_unix_secs == 0 {
        return Err(IncidentTelemetryBundleError::InvalidGeneratedAt);
    }
    if draft.profile.trim().is_empty() {
        return Err(IncidentTelemetryBundleError::InvalidProfile);
    }
    if draft.source_commit.trim().is_empty() {
        return Err(IncidentTelemetryBundleError::InvalidSourceCommit);
    }
    Ok(())
}

fn validate_bundle_fields(
    bundle: &IncidentTelemetryBundle,
) -> Result<(), IncidentTelemetryBundleError> {
    if bundle.incident_id.trim().is_empty() {
        return Err(IncidentTelemetryBundleError::InvalidIncidentId);
    }
    if bundle.generated_at_unix_secs == 0 {
        return Err(IncidentTelemetryBundleError::InvalidGeneratedAt);
    }
    if bundle.profile.trim().is_empty() {
        return Err(IncidentTelemetryBundleError::InvalidProfile);
    }
    if bundle.source_commit.trim().is_empty() {
        return Err(IncidentTelemetryBundleError::InvalidSourceCommit);
    }
    if !is_valid_sha256_hex(&bundle.bundle_sha256) {
        return Err(IncidentTelemetryBundleError::InvalidArtifactDigest);
    }
    Ok(())
}

fn sort_bundle_payload(
    telemetry: &mut [IncidentTelemetrySignal],
    timeline: &mut [IncidentTimelineEvent],
    artifacts: &mut [IncidentArtifact],
) {
    telemetry.sort_by(|left, right| {
        (
            left.signal_name.as_str(),
            left.source.as_str(),
            left.unit.as_str(),
            left.value.as_str(),
        )
            .cmp(&(
                right.signal_name.as_str(),
                right.source.as_str(),
                right.unit.as_str(),
                right.value.as_str(),
            ))
    });
    timeline.sort_by(|left, right| {
        (left.unix_secs, left.phase.as_str(), left.detail.as_str()).cmp(&(
            right.unix_secs,
            right.phase.as_str(),
            right.detail.as_str(),
        ))
    });
    artifacts.sort_by(|left, right| {
        (
            left.logical_name.as_str(),
            left.relative_path.as_str(),
            left.sha256.as_str(),
            left.size_bytes,
        )
            .cmp(&(
                right.logical_name.as_str(),
                right.relative_path.as_str(),
                right.sha256.as_str(),
                right.size_bytes,
            ))
    });
}

fn ensure_unique_artifacts(
    artifacts: &[IncidentArtifact],
) -> Result<(), IncidentTelemetryBundleError> {
    let mut logical_names = HashSet::new();
    let mut relative_paths = HashSet::new();
    for artifact in artifacts {
        if !logical_names.insert(artifact.logical_name.as_str()) {
            return Err(IncidentTelemetryBundleError::DuplicateArtifactLogicalName(
                artifact.logical_name.clone(),
            ));
        }
        if !relative_paths.insert(artifact.relative_path.as_str()) {
            return Err(IncidentTelemetryBundleError::DuplicateArtifactPath(
                artifact.relative_path.clone(),
            ));
        }
    }
    Ok(())
}

fn compute_bundle_sha256(
    bundle: &IncidentTelemetryBundle,
) -> Result<String, IncidentTelemetryBundleError> {
    #[derive(Serialize)]
    struct CanonicalBundle<'a> {
        format_kind: &'a str,
        schema_version: &'a str,
        incident_id: &'a str,
        generated_at_unix_secs: u64,
        profile: &'a str,
        source_commit: &'a str,
        telemetry: &'a [IncidentTelemetrySignal],
        timeline: &'a [IncidentTimelineEvent],
        artifacts: &'a [IncidentArtifact],
    }

    let canonical = CanonicalBundle {
        format_kind: &bundle.format_kind,
        schema_version: &bundle.schema_version,
        incident_id: &bundle.incident_id,
        generated_at_unix_secs: bundle.generated_at_unix_secs,
        profile: &bundle.profile,
        source_commit: &bundle.source_commit,
        telemetry: &bundle.telemetry,
        timeline: &bundle.timeline,
        artifacts: &bundle.artifacts,
    };
    let payload = serde_json::to_vec(&canonical)
        .map_err(|error| IncidentTelemetryBundleError::Serialization(error.to_string()))?;
    let digest = Sha256::digest(payload);
    Ok(format!("{:x}", digest))
}

fn is_valid_sha256_hex(input: &str) -> bool {
    input.len() == 64 && input.bytes().all(|byte| byte.is_ascii_hexdigit())
}

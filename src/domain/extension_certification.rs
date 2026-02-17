use crate::domain::extension_process_boundary::{
    ExtensionProcessBoundaryContract, ExtensionProcessBoundaryError, ExtensionProcessBoundaryFormat,
};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::HashSet;
use std::fmt;
use thiserror::Error;

pub const EXTENSION_CERTIFICATION_REPORT_KIND: &str = "grip.extensibility.certification_report";
pub const CURRENT_EXTENSION_CERTIFICATION_SCHEMA_VERSION: &str = "v1.0";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CertificationArea {
    Security,
    Latency,
    ResourceProfile,
}

impl CertificationArea {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Security => "security",
            Self::Latency => "latency",
            Self::ResourceProfile => "resource_profile",
        }
    }
}

impl fmt::Display for CertificationArea {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtensionCertificationEvidence {
    pub signed_package: bool,
    pub capability_grants_declared: bool,
    pub deny_network_egress_enabled: bool,
    pub audit_log_emitted: bool,
    pub policy_eval_p99_ms: u64,
    pub hook_p99_ms: u64,
    pub peak_cpu_percent: u8,
    pub peak_memory_mib: u32,
    pub timeout_kill_enforced: bool,
}

impl Default for ExtensionCertificationEvidence {
    fn default() -> Self {
        Self {
            signed_package: true,
            capability_grants_declared: true,
            deny_network_egress_enabled: true,
            audit_log_emitted: true,
            policy_eval_p99_ms: 150,
            hook_p99_ms: 400,
            peak_cpu_percent: 15,
            peak_memory_mib: 64,
            timeout_kill_enforced: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtensionCertificationCheckResult {
    pub check_id: String,
    pub area: CertificationArea,
    pub passed: bool,
    pub expected: String,
    pub observed: String,
    pub remediation: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtensionCertificationReport {
    pub format_kind: String,
    pub schema_version: String,
    pub extension_name: String,
    pub extension_version: String,
    pub process_boundary_schema_version: String,
    pub certified: bool,
    pub checks: Vec<ExtensionCertificationCheckResult>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Semver {
    major: u64,
    minor: u64,
    patch: u64,
}

impl Semver {
    fn parse(raw: &str) -> Result<Self, ExtensionCertificationError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(ExtensionCertificationError::InvalidExtensionVersion {
                value: raw.to_string(),
            });
        }
        let parts = trimmed.split('.').collect::<Vec<_>>();
        if parts.len() != 3 {
            return Err(ExtensionCertificationError::InvalidExtensionVersion {
                value: raw.to_string(),
            });
        }
        let parse = |part: &str| -> Option<u64> {
            if part.is_empty() || !part.chars().all(|ch| ch.is_ascii_digit()) {
                return None;
            }
            part.parse::<u64>().ok()
        };

        let major =
            parse(parts[0]).ok_or(ExtensionCertificationError::InvalidExtensionVersion {
                value: raw.to_string(),
            })?;
        let minor =
            parse(parts[1]).ok_or(ExtensionCertificationError::InvalidExtensionVersion {
                value: raw.to_string(),
            })?;
        let patch =
            parse(parts[2]).ok_or(ExtensionCertificationError::InvalidExtensionVersion {
                value: raw.to_string(),
            })?;

        Ok(Self {
            major,
            minor,
            patch,
        })
    }
}

impl Ord for Semver {
    fn cmp(&self, other: &Self) -> Ordering {
        self.major
            .cmp(&other.major)
            .then(self.minor.cmp(&other.minor))
            .then(self.patch.cmp(&other.patch))
    }
}

impl PartialOrd for Semver {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ExtensionCertificationError {
    #[error("extension name must be non-empty")]
    InvalidExtensionName,
    #[error("invalid extension version semver `{value}`")]
    InvalidExtensionVersion { value: String },
    #[error("certification report format kind must be `{expected}` (got `{actual}`)")]
    InvalidFormatKind {
        expected: &'static str,
        actual: String,
    },
    #[error("certification report schema version must be `{expected}` (got `{actual}`)")]
    UnsupportedSchemaVersion {
        expected: &'static str,
        actual: String,
    },
    #[error("certification check id must be non-empty")]
    InvalidCheckId,
    #[error("missing checklist areas: {0}")]
    MissingChecklistAreas(String),
    #[error(
        "certified flag mismatch: expected `{expected}` from checks, report carried `{actual}`"
    )]
    CertificationFlagMismatch { expected: bool, actual: bool },
    #[error("failed to serialize extension certification report: {0}")]
    Serialization(String),
    #[error("failed to deserialize extension certification report: {0}")]
    Deserialization(String),
    #[error(transparent)]
    ProcessBoundary(#[from] ExtensionProcessBoundaryError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExtensionCertificationFormat;

impl ExtensionCertificationFormat {
    pub fn evaluate(
        extension_name: &str,
        extension_version: &str,
        contract: &ExtensionProcessBoundaryContract,
        evidence: &ExtensionCertificationEvidence,
    ) -> Result<ExtensionCertificationReport, ExtensionCertificationError> {
        validate_extension_metadata(extension_name, extension_version)?;
        ExtensionProcessBoundaryFormat::verify_contract(contract)?;

        let mut checks = Vec::with_capacity(9);
        let quotas = contract.quotas;
        let sandbox = &contract.sandbox;

        push_check(
            &mut checks,
            "security.signed_package",
            CertificationArea::Security,
            evidence.signed_package && sandbox.require_signed_packages,
            "signed package verification is required",
            format!(
                "signed_package={} policy_required={}",
                evidence.signed_package, sandbox.require_signed_packages
            ),
            "sign plugin artifacts and enforce signature verification in loader",
        );
        push_check(
            &mut checks,
            "security.capability_grants",
            CertificationArea::Security,
            evidence.capability_grants_declared && sandbox.require_capability_grants,
            "explicit capability grants are required",
            format!(
                "capability_grants_declared={} policy_required={}",
                evidence.capability_grants_declared, sandbox.require_capability_grants
            ),
            "declare least-privilege capability manifest and enforce at runtime boundary",
        );
        push_check(
            &mut checks,
            "security.deny_network_egress",
            CertificationArea::Security,
            evidence.deny_network_egress_enabled && sandbox.deny_network_egress,
            "network egress must be deny-by-default",
            format!(
                "deny_network_egress_enabled={} policy_required={}",
                evidence.deny_network_egress_enabled, sandbox.deny_network_egress
            ),
            "run extension in a sandbox profile with deny-by-default egress",
        );
        push_check(
            &mut checks,
            "security.audit_invocations",
            CertificationArea::Security,
            evidence.audit_log_emitted && sandbox.audit_each_invocation,
            "every invocation must emit audit events",
            format!(
                "audit_log_emitted={} policy_required={}",
                evidence.audit_log_emitted, sandbox.audit_each_invocation
            ),
            "emit invocation-level audit events with stable request and decision IDs",
        );
        push_check(
            &mut checks,
            "latency.policy_eval_p99",
            CertificationArea::Latency,
            evidence.policy_eval_p99_ms <= quotas.policy_eval_timeout_budget_ms,
            format!(
                "policy_eval p99 must be <= {}ms",
                quotas.policy_eval_timeout_budget_ms
            ),
            format!("policy_eval p99 observed {}ms", evidence.policy_eval_p99_ms),
            "optimize policy hooks (cache lookups/precompute) to stay within 250ms budget",
        );
        push_check(
            &mut checks,
            "latency.hook_p99",
            CertificationArea::Latency,
            evidence.hook_p99_ms <= quotas.hook_timeout_budget_ms,
            format!("hook p99 must be <= {}ms", quotas.hook_timeout_budget_ms),
            format!("hook p99 observed {}ms", evidence.hook_p99_ms),
            "reduce hook work and avoid synchronous blocking in extension path",
        );
        push_check(
            &mut checks,
            "resource.cpu_peak",
            CertificationArea::ResourceProfile,
            evidence.peak_cpu_percent <= quotas.cpu_limit_percent,
            format!("cpu peak must be <= {}%", quotas.cpu_limit_percent),
            format!("cpu peak observed {}%", evidence.peak_cpu_percent),
            "reduce CPU-intensive work or split work across bounded asynchronous steps",
        );
        push_check(
            &mut checks,
            "resource.memory_peak",
            CertificationArea::ResourceProfile,
            evidence.peak_memory_mib <= quotas.memory_limit_mib,
            format!("memory peak must be <= {}MiB", quotas.memory_limit_mib),
            format!("memory peak observed {}MiB", evidence.peak_memory_mib),
            "reduce retained heap and batch sizes to fit memory envelope",
        );
        push_check(
            &mut checks,
            "resource.kill_on_timeout",
            CertificationArea::ResourceProfile,
            evidence.timeout_kill_enforced && sandbox.kill_on_timeout,
            "timeout breach must trigger worker kill",
            format!(
                "timeout_kill_enforced={} policy_required={}",
                evidence.timeout_kill_enforced, sandbox.kill_on_timeout
            ),
            "wire kill-on-timeout and verify supervisor restarts with bounded backoff",
        );

        let certified = checks.iter().all(|check| check.passed);

        Ok(ExtensionCertificationReport {
            format_kind: EXTENSION_CERTIFICATION_REPORT_KIND.to_string(),
            schema_version: CURRENT_EXTENSION_CERTIFICATION_SCHEMA_VERSION.to_string(),
            extension_name: extension_name.trim().to_string(),
            extension_version: extension_version.trim().to_string(),
            process_boundary_schema_version: contract.schema_version.clone(),
            certified,
            checks,
        })
    }

    pub fn verify_report(
        report: &ExtensionCertificationReport,
    ) -> Result<(), ExtensionCertificationError> {
        if report.format_kind != EXTENSION_CERTIFICATION_REPORT_KIND {
            return Err(ExtensionCertificationError::InvalidFormatKind {
                expected: EXTENSION_CERTIFICATION_REPORT_KIND,
                actual: report.format_kind.clone(),
            });
        }
        if report.schema_version != CURRENT_EXTENSION_CERTIFICATION_SCHEMA_VERSION {
            return Err(ExtensionCertificationError::UnsupportedSchemaVersion {
                expected: CURRENT_EXTENSION_CERTIFICATION_SCHEMA_VERSION,
                actual: report.schema_version.clone(),
            });
        }

        validate_extension_metadata(&report.extension_name, &report.extension_version)?;

        let mut seen_areas = HashSet::new();
        for check in &report.checks {
            if check.check_id.trim().is_empty() {
                return Err(ExtensionCertificationError::InvalidCheckId);
            }
            seen_areas.insert(check.area);
        }

        let mut missing_areas = Vec::new();
        for required in [
            CertificationArea::Security,
            CertificationArea::Latency,
            CertificationArea::ResourceProfile,
        ] {
            if !seen_areas.contains(&required) {
                missing_areas.push(required.as_str().to_string());
            }
        }
        if !missing_areas.is_empty() {
            missing_areas.sort();
            return Err(ExtensionCertificationError::MissingChecklistAreas(
                missing_areas.join(", "),
            ));
        }

        let expected_certified = report.checks.iter().all(|check| check.passed);
        if report.certified != expected_certified {
            return Err(ExtensionCertificationError::CertificationFlagMismatch {
                expected: expected_certified,
                actual: report.certified,
            });
        }

        Ok(())
    }

    pub fn export_to_json(
        report: &ExtensionCertificationReport,
    ) -> Result<String, ExtensionCertificationError> {
        Self::verify_report(report)?;
        serde_json::to_string_pretty(report)
            .map_err(|error| ExtensionCertificationError::Serialization(error.to_string()))
    }

    pub fn import_from_json(
        json: &str,
    ) -> Result<ExtensionCertificationReport, ExtensionCertificationError> {
        let report = serde_json::from_str::<ExtensionCertificationReport>(json)
            .map_err(|error| ExtensionCertificationError::Deserialization(error.to_string()))?;
        Self::verify_report(&report)?;
        Ok(report)
    }
}

pub fn render_extension_certification_summary_markdown(
    report: &ExtensionCertificationReport,
) -> String {
    let mut markdown = String::new();
    markdown.push_str("# Phase 04 Extension Certification Summary\n\n");
    markdown.push_str(&format!("- extension: `{}`\n", report.extension_name));
    markdown.push_str(&format!(
        "- extension version: `{}`\n",
        report.extension_version
    ));
    markdown.push_str(&format!(
        "- process boundary schema version: `{}`\n",
        report.process_boundary_schema_version
    ));
    markdown.push_str(&format!("- certified: `{}`\n\n", report.certified));

    markdown.push_str("| check_id | area | passed | expected | observed |\n");
    markdown.push_str("| --- | --- | --- | --- | --- |\n");
    for check in &report.checks {
        markdown.push_str(&format!(
            "| `{}` | `{}` | `{}` | {} | {} |\n",
            check.check_id, check.area, check.passed, check.expected, check.observed
        ));
        if let Some(remediation) = &check.remediation {
            markdown.push_str(&format!("|  |  |  | remediation | {} |\n", remediation));
        }
    }

    markdown
}

fn validate_extension_metadata(
    extension_name: &str,
    extension_version: &str,
) -> Result<(), ExtensionCertificationError> {
    if extension_name.trim().is_empty() {
        return Err(ExtensionCertificationError::InvalidExtensionName);
    }
    Semver::parse(extension_version)?;
    Ok(())
}

fn push_check(
    checks: &mut Vec<ExtensionCertificationCheckResult>,
    check_id: &str,
    area: CertificationArea,
    passed: bool,
    expected: impl Into<String>,
    observed: impl Into<String>,
    remediation_if_failed: &str,
) {
    checks.push(ExtensionCertificationCheckResult {
        check_id: check_id.to_string(),
        area,
        passed,
        expected: expected.into(),
        observed: observed.into(),
        remediation: if passed {
            None
        } else {
            Some(remediation_if_failed.to_string())
        },
    });
}

#[cfg(test)]
mod tests {
    use super::{
        ExtensionCertificationError, ExtensionCertificationEvidence, ExtensionCertificationFormat,
    };
    use crate::domain::extension_process_boundary::ExtensionProcessBoundaryFormat;

    #[test]
    fn evaluate_certifies_when_all_security_latency_and_resource_checks_pass() {
        let contract = ExtensionProcessBoundaryFormat::default_contract();
        let evidence = ExtensionCertificationEvidence::default();
        let report =
            ExtensionCertificationFormat::evaluate("policy-gate", "1.2.3", &contract, &evidence)
                .expect("certification report");
        assert!(report.certified);
        assert!(report.checks.iter().all(|check| check.passed));
    }

    #[test]
    fn evaluate_reports_failures_for_budget_or_timeout_breaches() {
        let contract = ExtensionProcessBoundaryFormat::default_contract();
        let evidence = ExtensionCertificationEvidence {
            policy_eval_p99_ms: 300,
            peak_cpu_percent: 60,
            timeout_kill_enforced: false,
            ..ExtensionCertificationEvidence::default()
        };
        let report =
            ExtensionCertificationFormat::evaluate("policy-gate", "1.2.3", &contract, &evidence)
                .expect("certification report");
        assert!(!report.certified);
        assert!(report
            .checks
            .iter()
            .any(|check| check.check_id == "latency.policy_eval_p99" && !check.passed));
        assert!(report
            .checks
            .iter()
            .any(|check| check.check_id == "resource.cpu_peak" && !check.passed));
        assert!(report
            .checks
            .iter()
            .any(|check| check.check_id == "resource.kill_on_timeout" && !check.passed));
    }

    #[test]
    fn verify_rejects_certified_flag_mismatch() {
        let contract = ExtensionProcessBoundaryFormat::default_contract();
        let evidence = ExtensionCertificationEvidence {
            policy_eval_p99_ms: 400,
            ..ExtensionCertificationEvidence::default()
        };
        let mut report =
            ExtensionCertificationFormat::evaluate("policy-gate", "1.2.3", &contract, &evidence)
                .expect("certification report");
        report.certified = true;

        let err = ExtensionCertificationFormat::verify_report(&report)
            .expect_err("mismatched certified flag");
        assert!(matches!(
            err,
            ExtensionCertificationError::CertificationFlagMismatch {
                expected: false,
                actual: true
            }
        ));
    }
}

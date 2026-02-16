use crate::domain::hook_lifecycle::{HookName, CURRENT_HOOK_LIFECYCLE_SCHEMA_VERSION};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::HashSet;
use thiserror::Error;

pub const PLUGIN_SDK_CONTRACT_KIND: &str = "grip.extensibility.plugin_sdk_contract";
pub const CURRENT_PLUGIN_SDK_CONTRACT_SCHEMA_VERSION: &str = "v1.0";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SemverCompatibilityPolicy {
    MajorEqualRuntimeGteMinimum,
}

impl SemverCompatibilityPolicy {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::MajorEqualRuntimeGteMinimum => "major_equal_runtime_gte_minimum",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginSdkContract {
    pub format_kind: String,
    pub schema_version: String,
    pub sdk_name: String,
    pub sdk_version: String,
    pub semver_policy: SemverCompatibilityPolicy,
    pub minimum_runtime_version: String,
    pub hook_lifecycle_schema_version: String,
    pub hooks: Vec<HookName>,
    pub capabilities: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginSdkCompatibilityReport {
    pub runtime_sdk_version: String,
    pub runtime_hook_lifecycle_schema_version: String,
    pub compatible: bool,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Semver {
    major: u64,
    minor: u64,
    patch: u64,
}

impl Semver {
    fn parse(raw: &str, field_name: &'static str) -> Result<Self, PluginSdkContractError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(PluginSdkContractError::InvalidSemver {
                field: field_name,
                value: raw.to_string(),
            });
        }

        let parts = trimmed.split('.').collect::<Vec<_>>();
        if parts.len() != 3 {
            return Err(PluginSdkContractError::InvalidSemver {
                field: field_name,
                value: raw.to_string(),
            });
        }

        let parse_part = |part: &str| -> Option<u64> {
            if part.is_empty() || !part.chars().all(|ch| ch.is_ascii_digit()) {
                return None;
            }
            part.parse::<u64>().ok()
        };

        let major = parse_part(parts[0]).ok_or(PluginSdkContractError::InvalidSemver {
            field: field_name,
            value: raw.to_string(),
        })?;
        let minor = parse_part(parts[1]).ok_or(PluginSdkContractError::InvalidSemver {
            field: field_name,
            value: raw.to_string(),
        })?;
        let patch = parse_part(parts[2]).ok_or(PluginSdkContractError::InvalidSemver {
            field: field_name,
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
pub enum PluginSdkContractError {
    #[error("plugin sdk contract format kind must be `{expected}` (got `{actual}`)")]
    InvalidFormatKind {
        expected: &'static str,
        actual: String,
    },
    #[error("plugin sdk contract schema version must be `{expected}` (got `{actual}`)")]
    UnsupportedSchemaVersion {
        expected: &'static str,
        actual: String,
    },
    #[error("plugin sdk name must be non-empty")]
    InvalidSdkName,
    #[error("invalid semver for `{field}`: `{value}`")]
    InvalidSemver { field: &'static str, value: String },
    #[error("hook lifecycle schema version must be non-empty")]
    InvalidHookLifecycleSchemaVersion,
    #[error("duplicate hook entry `{0}`")]
    DuplicateHook(HookName),
    #[error("missing required hooks: {0}")]
    MissingRequiredHooks(String),
    #[error("capabilities must contain non-empty strings")]
    InvalidCapability,
    #[error("duplicate capability `{0}`")]
    DuplicateCapability(String),
    #[error("failed to serialize plugin sdk contract: {0}")]
    Serialization(String),
    #[error("failed to deserialize plugin sdk contract: {0}")]
    Deserialization(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PluginSdkContractFormat;

impl PluginSdkContractFormat {
    pub fn default_contract() -> PluginSdkContract {
        PluginSdkContract {
            format_kind: PLUGIN_SDK_CONTRACT_KIND.to_string(),
            schema_version: CURRENT_PLUGIN_SDK_CONTRACT_SCHEMA_VERSION.to_string(),
            sdk_name: "grip-plugin-sdk".to_string(),
            sdk_version: "1.0.0".to_string(),
            semver_policy: SemverCompatibilityPolicy::MajorEqualRuntimeGteMinimum,
            minimum_runtime_version: "1.0.0".to_string(),
            hook_lifecycle_schema_version: CURRENT_HOOK_LIFECYCLE_SCHEMA_VERSION.to_string(),
            hooks: vec![
                HookName::PreAuth,
                HookName::PostAuth,
                HookName::PolicyEval,
                HookName::EndpointLifecycle,
            ],
            capabilities: vec![
                "policy_evaluation".to_string(),
                "auth_hooks".to_string(),
                "endpoint_lifecycle_hooks".to_string(),
            ],
        }
    }

    pub fn verify_contract(contract: &PluginSdkContract) -> Result<(), PluginSdkContractError> {
        if contract.format_kind != PLUGIN_SDK_CONTRACT_KIND {
            return Err(PluginSdkContractError::InvalidFormatKind {
                expected: PLUGIN_SDK_CONTRACT_KIND,
                actual: contract.format_kind.clone(),
            });
        }
        if contract.schema_version != CURRENT_PLUGIN_SDK_CONTRACT_SCHEMA_VERSION {
            return Err(PluginSdkContractError::UnsupportedSchemaVersion {
                expected: CURRENT_PLUGIN_SDK_CONTRACT_SCHEMA_VERSION,
                actual: contract.schema_version.clone(),
            });
        }
        if contract.sdk_name.trim().is_empty() {
            return Err(PluginSdkContractError::InvalidSdkName);
        }

        let _sdk_version = Semver::parse(&contract.sdk_version, "sdk_version")?;
        let _minimum_runtime_version =
            Semver::parse(&contract.minimum_runtime_version, "minimum_runtime_version")?;

        if contract.hook_lifecycle_schema_version.trim().is_empty() {
            return Err(PluginSdkContractError::InvalidHookLifecycleSchemaVersion);
        }

        let mut hooks_seen = HashSet::new();
        for hook in &contract.hooks {
            if !hooks_seen.insert(*hook) {
                return Err(PluginSdkContractError::DuplicateHook(*hook));
            }
        }

        let required_hooks = [
            HookName::PreAuth,
            HookName::PostAuth,
            HookName::PolicyEval,
            HookName::EndpointLifecycle,
        ];
        let mut missing = Vec::new();
        for required in required_hooks {
            if !hooks_seen.contains(&required) {
                missing.push(required.as_str().to_string());
            }
        }
        if !missing.is_empty() {
            missing.sort();
            return Err(PluginSdkContractError::MissingRequiredHooks(
                missing.join(", "),
            ));
        }

        let mut capabilities_seen = HashSet::new();
        for capability in &contract.capabilities {
            let capability = capability.trim();
            if capability.is_empty() {
                return Err(PluginSdkContractError::InvalidCapability);
            }
            if !capabilities_seen.insert(capability.to_string()) {
                return Err(PluginSdkContractError::DuplicateCapability(
                    capability.to_string(),
                ));
            }
        }

        Ok(())
    }

    pub fn evaluate_runtime_compatibility(
        contract: &PluginSdkContract,
        runtime_sdk_version: &str,
        runtime_hook_lifecycle_schema_version: &str,
    ) -> Result<PluginSdkCompatibilityReport, PluginSdkContractError> {
        Self::verify_contract(contract)?;

        let runtime_version = Semver::parse(runtime_sdk_version, "runtime_sdk_version")?;
        let sdk_version = Semver::parse(&contract.sdk_version, "sdk_version")?;
        let minimum_runtime =
            Semver::parse(&contract.minimum_runtime_version, "minimum_runtime_version")?;

        let mut reasons = Vec::new();

        match contract.semver_policy {
            SemverCompatibilityPolicy::MajorEqualRuntimeGteMinimum => {
                if runtime_version.major != sdk_version.major {
                    reasons.push(format!(
                        "major version mismatch: runtime={} contract={}",
                        runtime_version.major, sdk_version.major
                    ));
                }
                if runtime_version < minimum_runtime {
                    reasons.push(format!(
                        "runtime version {} is lower than minimum required {}",
                        runtime_sdk_version.trim(),
                        contract.minimum_runtime_version
                    ));
                }
            }
        }

        if runtime_hook_lifecycle_schema_version.trim()
            != contract.hook_lifecycle_schema_version.trim()
        {
            reasons.push(format!(
                "hook lifecycle schema mismatch: runtime={} contract={}",
                runtime_hook_lifecycle_schema_version.trim(),
                contract.hook_lifecycle_schema_version
            ));
        }

        Ok(PluginSdkCompatibilityReport {
            runtime_sdk_version: runtime_sdk_version.trim().to_string(),
            runtime_hook_lifecycle_schema_version: runtime_hook_lifecycle_schema_version
                .trim()
                .to_string(),
            compatible: reasons.is_empty(),
            reasons,
        })
    }

    pub fn export_to_json(contract: &PluginSdkContract) -> Result<String, PluginSdkContractError> {
        Self::verify_contract(contract)?;
        serde_json::to_string_pretty(contract)
            .map_err(|error| PluginSdkContractError::Serialization(error.to_string()))
    }

    pub fn import_from_json(json: &str) -> Result<PluginSdkContract, PluginSdkContractError> {
        let contract = serde_json::from_str::<PluginSdkContract>(json)
            .map_err(|error| PluginSdkContractError::Deserialization(error.to_string()))?;
        Self::verify_contract(&contract)?;
        Ok(contract)
    }
}

pub fn render_plugin_sdk_compatibility_summary_markdown(
    contract: &PluginSdkContract,
    report: &PluginSdkCompatibilityReport,
) -> String {
    let mut markdown = String::new();
    markdown.push_str("# Phase 04 Plugin SDK Contract Summary\n\n");
    markdown.push_str(&format!("- format kind: `{}`\n", contract.format_kind));
    markdown.push_str(&format!(
        "- schema version: `{}`\n",
        contract.schema_version
    ));
    markdown.push_str(&format!("- sdk name: `{}`\n", contract.sdk_name));
    markdown.push_str(&format!("- sdk version: `{}`\n", contract.sdk_version));
    markdown.push_str(&format!(
        "- semver policy: `{}`\n",
        contract.semver_policy.as_str()
    ));
    markdown.push_str(&format!(
        "- minimum runtime version: `{}`\n",
        contract.minimum_runtime_version
    ));
    markdown.push_str(&format!(
        "- hook lifecycle schema version: `{}`\n\n",
        contract.hook_lifecycle_schema_version
    ));

    markdown.push_str("## Hooks\n\n");
    let mut hooks = contract
        .hooks
        .iter()
        .map(|hook| hook.as_str())
        .collect::<Vec<_>>();
    hooks.sort();
    for hook in hooks {
        markdown.push_str(&format!("- `{hook}`\n"));
    }

    markdown.push_str("\n## Capabilities\n\n");
    let mut capabilities = contract.capabilities.clone();
    capabilities.sort();
    for capability in capabilities {
        markdown.push_str(&format!("- `{}`\n", capability));
    }

    markdown.push_str("\n## Compatibility Evaluation\n\n");
    markdown.push_str(&format!(
        "- runtime sdk version: `{}`\n",
        report.runtime_sdk_version
    ));
    markdown.push_str(&format!(
        "- runtime hook lifecycle schema version: `{}`\n",
        report.runtime_hook_lifecycle_schema_version
    ));
    markdown.push_str(&format!("- compatible: `{}`\n", report.compatible));

    if report.reasons.is_empty() {
        markdown.push_str("- reasons: none\n");
    } else {
        markdown.push_str("- reasons:\n");
        for reason in &report.reasons {
            markdown.push_str(&format!("  - {reason}\n"));
        }
    }

    markdown
}

#[cfg(test)]
mod tests {
    use super::{PluginSdkContractError, PluginSdkContractFormat, PLUGIN_SDK_CONTRACT_KIND};

    #[test]
    fn default_contract_verifies() {
        let contract = PluginSdkContractFormat::default_contract();
        PluginSdkContractFormat::verify_contract(&contract).expect("default contract");
        assert_eq!(contract.format_kind, PLUGIN_SDK_CONTRACT_KIND);
    }

    #[test]
    fn semver_parser_rejects_invalid_shape() {
        let mut contract = PluginSdkContractFormat::default_contract();
        contract.sdk_version = "1.0".to_string();
        let err = PluginSdkContractFormat::verify_contract(&contract).expect_err("invalid semver");
        assert!(matches!(
            err,
            PluginSdkContractError::InvalidSemver {
                field: "sdk_version",
                ..
            }
        ));
    }

    #[test]
    fn compatibility_rejects_major_mismatch() {
        let contract = PluginSdkContractFormat::default_contract();
        let report =
            PluginSdkContractFormat::evaluate_runtime_compatibility(&contract, "2.0.0", "v1.0")
                .expect("compatibility report");
        assert!(!report.compatible);
        assert!(report
            .reasons
            .iter()
            .any(|reason| reason.contains("major version mismatch")));
    }
}

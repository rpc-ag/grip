use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fmt;
use thiserror::Error;

pub const HOOK_LIFECYCLE_SPEC_KIND: &str = "grip.extensibility.hook_lifecycle";
pub const CURRENT_HOOK_LIFECYCLE_SCHEMA_VERSION: &str = "v1.0";

pub const POLICY_EVAL_TIMEOUT_BUDGET_MS: u64 = 250;
pub const DEFAULT_HOOK_TIMEOUT_BUDGET_MS: u64 = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HookName {
    PreAuth,
    PostAuth,
    PolicyEval,
    EndpointLifecycle,
}

impl HookName {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PreAuth => "pre_auth",
            Self::PostAuth => "post_auth",
            Self::PolicyEval => "policy_eval",
            Self::EndpointLifecycle => "endpoint_lifecycle",
        }
    }
}

impl fmt::Display for HookName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HookFailureMode {
    DenyOnError,
    DegradedContinue,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HookLifecycleEntry {
    pub hook: HookName,
    pub timeout_budget_ms: u64,
    pub failure_mode: HookFailureMode,
    pub side_effect_free_on_timeout: bool,
}

impl HookLifecycleEntry {
    pub fn new(
        hook: HookName,
        timeout_budget_ms: u64,
        failure_mode: HookFailureMode,
        side_effect_free_on_timeout: bool,
    ) -> Result<Self, HookLifecycleError> {
        if timeout_budget_ms == 0 {
            return Err(HookLifecycleError::InvalidTimeoutBudget { hook });
        }
        let max_budget = if hook == HookName::PolicyEval {
            POLICY_EVAL_TIMEOUT_BUDGET_MS
        } else {
            DEFAULT_HOOK_TIMEOUT_BUDGET_MS
        };
        if timeout_budget_ms > max_budget {
            return Err(HookLifecycleError::TimeoutBudgetExceedsLimit {
                hook,
                timeout_budget_ms,
                max_budget_ms: max_budget,
            });
        }

        Ok(Self {
            hook,
            timeout_budget_ms,
            failure_mode,
            side_effect_free_on_timeout,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HookLifecycleSpec {
    pub format_kind: String,
    pub schema_version: String,
    pub entries: Vec<HookLifecycleEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum HookLifecycleError {
    #[error("hook lifecycle format kind must be `{expected}` (got `{actual}`)")]
    InvalidFormatKind {
        expected: &'static str,
        actual: String,
    },
    #[error("hook lifecycle schema version must be `{expected}` (got `{actual}`)")]
    UnsupportedSchemaVersion {
        expected: &'static str,
        actual: String,
    },
    #[error("duplicate hook entry `{0}`")]
    DuplicateHookEntry(HookName),
    #[error("missing hook entries: {0}")]
    MissingHookEntries(String),
    #[error("timeout budget for `{hook}` must be > 0")]
    InvalidTimeoutBudget { hook: HookName },
    #[error(
        "timeout budget for `{hook}` exceeds limit: budget={timeout_budget_ms}ms max={max_budget_ms}ms"
    )]
    TimeoutBudgetExceedsLimit {
        hook: HookName,
        timeout_budget_ms: u64,
        max_budget_ms: u64,
    },
    #[error("failed to serialize hook lifecycle spec: {0}")]
    Serialization(String),
    #[error("failed to deserialize hook lifecycle spec: {0}")]
    Deserialization(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HookLifecycleSpecFormat;

impl HookLifecycleSpecFormat {
    pub fn default_spec() -> HookLifecycleSpec {
        HookLifecycleSpec {
            format_kind: HOOK_LIFECYCLE_SPEC_KIND.to_string(),
            schema_version: CURRENT_HOOK_LIFECYCLE_SCHEMA_VERSION.to_string(),
            entries: vec![
                HookLifecycleEntry::new(
                    HookName::PreAuth,
                    DEFAULT_HOOK_TIMEOUT_BUDGET_MS,
                    HookFailureMode::DenyOnError,
                    true,
                )
                .expect("default pre_auth entry"),
                HookLifecycleEntry::new(
                    HookName::PostAuth,
                    DEFAULT_HOOK_TIMEOUT_BUDGET_MS,
                    HookFailureMode::DegradedContinue,
                    true,
                )
                .expect("default post_auth entry"),
                HookLifecycleEntry::new(
                    HookName::PolicyEval,
                    POLICY_EVAL_TIMEOUT_BUDGET_MS,
                    HookFailureMode::DenyOnError,
                    true,
                )
                .expect("default policy_eval entry"),
                HookLifecycleEntry::new(
                    HookName::EndpointLifecycle,
                    DEFAULT_HOOK_TIMEOUT_BUDGET_MS,
                    HookFailureMode::DegradedContinue,
                    true,
                )
                .expect("default endpoint_lifecycle entry"),
            ],
        }
    }

    pub fn verify_spec(spec: &HookLifecycleSpec) -> Result<(), HookLifecycleError> {
        if spec.format_kind != HOOK_LIFECYCLE_SPEC_KIND {
            return Err(HookLifecycleError::InvalidFormatKind {
                expected: HOOK_LIFECYCLE_SPEC_KIND,
                actual: spec.format_kind.clone(),
            });
        }
        if spec.schema_version != CURRENT_HOOK_LIFECYCLE_SCHEMA_VERSION {
            return Err(HookLifecycleError::UnsupportedSchemaVersion {
                expected: CURRENT_HOOK_LIFECYCLE_SCHEMA_VERSION,
                actual: spec.schema_version.clone(),
            });
        }

        let mut seen = HashSet::new();
        for entry in &spec.entries {
            HookLifecycleEntry::new(
                entry.hook,
                entry.timeout_budget_ms,
                entry.failure_mode,
                entry.side_effect_free_on_timeout,
            )?;
            if !seen.insert(entry.hook) {
                return Err(HookLifecycleError::DuplicateHookEntry(entry.hook));
            }
        }

        let required = [
            HookName::PreAuth,
            HookName::PostAuth,
            HookName::PolicyEval,
            HookName::EndpointLifecycle,
        ];
        let mut missing = Vec::new();
        for hook in required {
            if !seen.contains(&hook) {
                missing.push(hook.as_str().to_string());
            }
        }
        if !missing.is_empty() {
            missing.sort();
            return Err(HookLifecycleError::MissingHookEntries(missing.join(", ")));
        }

        Ok(())
    }

    pub fn export_to_json(spec: &HookLifecycleSpec) -> Result<String, HookLifecycleError> {
        Self::verify_spec(spec)?;
        serde_json::to_string_pretty(spec)
            .map_err(|error| HookLifecycleError::Serialization(error.to_string()))
    }

    pub fn import_from_json(json: &str) -> Result<HookLifecycleSpec, HookLifecycleError> {
        let spec = serde_json::from_str::<HookLifecycleSpec>(json)
            .map_err(|error| HookLifecycleError::Deserialization(error.to_string()))?;
        Self::verify_spec(&spec)?;
        Ok(spec)
    }
}

pub fn render_hook_lifecycle_summary_markdown(spec: &HookLifecycleSpec) -> String {
    let mut sorted = spec.entries.clone();
    sorted.sort_by_key(|entry| entry.hook.as_str());

    let mut markdown = String::new();
    markdown.push_str("# Phase 04 Hook Lifecycle Summary\n\n");
    markdown.push_str(&format!("- format kind: `{}`\n", spec.format_kind));
    markdown.push_str(&format!("- schema version: `{}`\n\n", spec.schema_version));
    markdown
        .push_str("| hook | timeout_budget_ms | failure_mode | side_effect_free_on_timeout |\n");
    markdown.push_str("| --- | ---: | --- | --- |\n");

    for entry in sorted {
        markdown.push_str(&format!(
            "| `{}` | {} | `{:?}` | {} |\n",
            entry.hook.as_str(),
            entry.timeout_budget_ms,
            entry.failure_mode,
            entry.side_effect_free_on_timeout
        ));
    }

    markdown
}

#[cfg(test)]
mod tests {
    use super::{
        HookLifecycleEntry, HookLifecycleError, HookLifecycleSpecFormat, HookName,
        DEFAULT_HOOK_TIMEOUT_BUDGET_MS, POLICY_EVAL_TIMEOUT_BUDGET_MS,
    };

    #[test]
    fn default_spec_contains_all_required_hooks_and_versions() {
        let spec = HookLifecycleSpecFormat::default_spec();
        HookLifecycleSpecFormat::verify_spec(&spec).expect("default spec should verify");
        assert_eq!(spec.format_kind, "grip.extensibility.hook_lifecycle");
        assert_eq!(spec.schema_version, "v1.0");
        assert_eq!(spec.entries.len(), 4);
    }

    #[test]
    fn policy_eval_timeout_budget_is_capped_to_250ms() {
        let err = HookLifecycleEntry::new(
            HookName::PolicyEval,
            POLICY_EVAL_TIMEOUT_BUDGET_MS + 1,
            super::HookFailureMode::DenyOnError,
            true,
        )
        .expect_err("policy_eval timeout above max should fail");
        assert!(matches!(
            err,
            HookLifecycleError::TimeoutBudgetExceedsLimit {
                hook: HookName::PolicyEval,
                timeout_budget_ms: 251,
                max_budget_ms: 250
            }
        ));
    }

    #[test]
    fn non_policy_hooks_are_capped_to_1000ms() {
        let err = HookLifecycleEntry::new(
            HookName::PreAuth,
            DEFAULT_HOOK_TIMEOUT_BUDGET_MS + 1,
            super::HookFailureMode::DenyOnError,
            true,
        )
        .expect_err("pre_auth timeout above max should fail");
        assert!(matches!(
            err,
            HookLifecycleError::TimeoutBudgetExceedsLimit {
                hook: HookName::PreAuth,
                timeout_budget_ms: 1001,
                max_budget_ms: 1000
            }
        ));
    }
}

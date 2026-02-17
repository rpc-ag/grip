use crate::domain::hook_lifecycle::{
    HookName, DEFAULT_HOOK_TIMEOUT_BUDGET_MS, POLICY_EVAL_TIMEOUT_BUDGET_MS,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fmt;
use thiserror::Error;

pub const EXTENSION_PROCESS_BOUNDARY_CONTRACT_KIND: &str =
    "grip.extensibility.process_boundary_contract";
pub const CURRENT_EXTENSION_PROCESS_BOUNDARY_SCHEMA_VERSION: &str = "v1.0";
pub const DEFAULT_EXTENSION_CPU_LIMIT_PERCENT: u8 = 20;
pub const DEFAULT_EXTENSION_MEMORY_LIMIT_MIB: u32 = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IpcTransport {
    UnixDomainSocket,
}

impl IpcTransport {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::UnixDomainSocket => "unix_domain_socket",
        }
    }
}

impl fmt::Display for IpcTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IpcMessageKind {
    InvokeHook,
    HookResult,
    Heartbeat,
    Shutdown,
    AuditEvent,
}

impl IpcMessageKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvokeHook => "invoke_hook",
            Self::HookResult => "hook_result",
            Self::Heartbeat => "heartbeat",
            Self::Shutdown => "shutdown",
            Self::AuditEvent => "audit_event",
        }
    }
}

impl fmt::Display for IpcMessageKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtensionSandboxPolicy {
    pub out_of_process_required: bool,
    pub deny_network_egress: bool,
    pub kill_on_timeout: bool,
    pub require_signed_packages: bool,
    pub require_capability_grants: bool,
    pub audit_each_invocation: bool,
}

impl Default for ExtensionSandboxPolicy {
    fn default() -> Self {
        Self {
            out_of_process_required: true,
            deny_network_egress: true,
            kill_on_timeout: true,
            require_signed_packages: true,
            require_capability_grants: true,
            audit_each_invocation: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtensionQuotaPolicy {
    pub cpu_limit_percent: u8,
    pub memory_limit_mib: u32,
    pub policy_eval_timeout_budget_ms: u64,
    pub hook_timeout_budget_ms: u64,
}

impl ExtensionQuotaPolicy {
    pub fn new(
        cpu_limit_percent: u8,
        memory_limit_mib: u32,
        policy_eval_timeout_budget_ms: u64,
        hook_timeout_budget_ms: u64,
    ) -> Result<Self, ExtensionProcessBoundaryError> {
        if cpu_limit_percent == 0 || cpu_limit_percent > 100 {
            return Err(ExtensionProcessBoundaryError::InvalidCpuLimitPercent {
                observed: cpu_limit_percent,
            });
        }
        if memory_limit_mib == 0 {
            return Err(ExtensionProcessBoundaryError::InvalidMemoryLimitMiB {
                observed: memory_limit_mib,
            });
        }
        if policy_eval_timeout_budget_ms == 0
            || policy_eval_timeout_budget_ms > POLICY_EVAL_TIMEOUT_BUDGET_MS
        {
            return Err(
                ExtensionProcessBoundaryError::InvalidPolicyEvalTimeoutBudget {
                    observed: policy_eval_timeout_budget_ms,
                    max_budget_ms: POLICY_EVAL_TIMEOUT_BUDGET_MS,
                },
            );
        }
        if hook_timeout_budget_ms == 0 || hook_timeout_budget_ms > DEFAULT_HOOK_TIMEOUT_BUDGET_MS {
            return Err(ExtensionProcessBoundaryError::InvalidHookTimeoutBudget {
                observed: hook_timeout_budget_ms,
                max_budget_ms: DEFAULT_HOOK_TIMEOUT_BUDGET_MS,
            });
        }

        Ok(Self {
            cpu_limit_percent,
            memory_limit_mib,
            policy_eval_timeout_budget_ms,
            hook_timeout_budget_ms,
        })
    }
}

impl Default for ExtensionQuotaPolicy {
    fn default() -> Self {
        Self {
            cpu_limit_percent: DEFAULT_EXTENSION_CPU_LIMIT_PERCENT,
            memory_limit_mib: DEFAULT_EXTENSION_MEMORY_LIMIT_MIB,
            policy_eval_timeout_budget_ms: POLICY_EVAL_TIMEOUT_BUDGET_MS,
            hook_timeout_budget_ms: DEFAULT_HOOK_TIMEOUT_BUDGET_MS,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtensionProcessBoundaryContract {
    pub format_kind: String,
    pub schema_version: String,
    pub ipc_transport: IpcTransport,
    pub message_kinds: Vec<IpcMessageKind>,
    pub sandbox: ExtensionSandboxPolicy,
    pub quotas: ExtensionQuotaPolicy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExtensionInvocationObservation {
    pub hook: HookName,
    pub cpu_percent: u8,
    pub memory_mib: u32,
    pub elapsed_ms: u64,
    pub network_egress_attempted: bool,
    pub process_boundary_healthy: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtensionExecutionDecision {
    Allow,
    Deny,
    KillWorker,
}

impl ExtensionExecutionDecision {
    pub fn label(self) -> &'static str {
        match self {
            Self::Allow => "allow",
            Self::Deny => "deny",
            Self::KillWorker => "kill_worker",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtensionExecutionReport {
    pub decision: ExtensionExecutionDecision,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ExtensionProcessBoundaryError {
    #[error("process boundary contract format kind must be `{expected}` (got `{actual}`)")]
    InvalidFormatKind {
        expected: &'static str,
        actual: String,
    },
    #[error("process boundary contract schema version must be `{expected}` (got `{actual}`)")]
    UnsupportedSchemaVersion {
        expected: &'static str,
        actual: String,
    },
    #[error("duplicate IPC message kind `{0}`")]
    DuplicateIpcMessageKind(IpcMessageKind),
    #[error("missing required IPC message kinds: {0}")]
    MissingRequiredIpcMessageKinds(String),
    #[error("extension execution must be out-of-process")]
    InProcessExecutionForbidden,
    #[error("network egress must be denied by default")]
    NetworkEgressNotDenied,
    #[error("kill-on-timeout must be enabled")]
    KillOnTimeoutRequired,
    #[error("signed package verification must be enabled")]
    SignedPackageRequirementMissing,
    #[error("capability grant verification must be enabled")]
    CapabilityGrantRequirementMissing,
    #[error("audit logging for each invocation must be enabled")]
    PerInvocationAuditMissing,
    #[error("cpu limit percent must be in 1..=100 (observed {observed})")]
    InvalidCpuLimitPercent { observed: u8 },
    #[error("memory limit MiB must be > 0 (observed {observed})")]
    InvalidMemoryLimitMiB { observed: u32 },
    #[error("policy_eval timeout budget must be in 1..={max_budget_ms}ms (observed {observed}ms)")]
    InvalidPolicyEvalTimeoutBudget { observed: u64, max_budget_ms: u64 },
    #[error("hook timeout budget must be in 1..={max_budget_ms}ms (observed {observed}ms)")]
    InvalidHookTimeoutBudget { observed: u64, max_budget_ms: u64 },
    #[error("observed cpu percent must be <= 100 (observed {observed})")]
    InvalidObservedCpuPercent { observed: u8 },
    #[error("observed elapsed milliseconds must be > 0")]
    InvalidObservedElapsedMs,
    #[error("failed to serialize process boundary contract: {0}")]
    Serialization(String),
    #[error("failed to deserialize process boundary contract: {0}")]
    Deserialization(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExtensionProcessBoundaryFormat;

impl ExtensionProcessBoundaryFormat {
    pub fn default_contract() -> ExtensionProcessBoundaryContract {
        ExtensionProcessBoundaryContract {
            format_kind: EXTENSION_PROCESS_BOUNDARY_CONTRACT_KIND.to_string(),
            schema_version: CURRENT_EXTENSION_PROCESS_BOUNDARY_SCHEMA_VERSION.to_string(),
            ipc_transport: IpcTransport::UnixDomainSocket,
            message_kinds: required_ipc_message_kinds().to_vec(),
            sandbox: ExtensionSandboxPolicy::default(),
            quotas: ExtensionQuotaPolicy::default(),
        }
    }

    pub fn verify_contract(
        contract: &ExtensionProcessBoundaryContract,
    ) -> Result<(), ExtensionProcessBoundaryError> {
        if contract.format_kind != EXTENSION_PROCESS_BOUNDARY_CONTRACT_KIND {
            return Err(ExtensionProcessBoundaryError::InvalidFormatKind {
                expected: EXTENSION_PROCESS_BOUNDARY_CONTRACT_KIND,
                actual: contract.format_kind.clone(),
            });
        }
        if contract.schema_version != CURRENT_EXTENSION_PROCESS_BOUNDARY_SCHEMA_VERSION {
            return Err(ExtensionProcessBoundaryError::UnsupportedSchemaVersion {
                expected: CURRENT_EXTENSION_PROCESS_BOUNDARY_SCHEMA_VERSION,
                actual: contract.schema_version.clone(),
            });
        }

        if !contract.sandbox.out_of_process_required {
            return Err(ExtensionProcessBoundaryError::InProcessExecutionForbidden);
        }
        if !contract.sandbox.deny_network_egress {
            return Err(ExtensionProcessBoundaryError::NetworkEgressNotDenied);
        }
        if !contract.sandbox.kill_on_timeout {
            return Err(ExtensionProcessBoundaryError::KillOnTimeoutRequired);
        }
        if !contract.sandbox.require_signed_packages {
            return Err(ExtensionProcessBoundaryError::SignedPackageRequirementMissing);
        }
        if !contract.sandbox.require_capability_grants {
            return Err(ExtensionProcessBoundaryError::CapabilityGrantRequirementMissing);
        }
        if !contract.sandbox.audit_each_invocation {
            return Err(ExtensionProcessBoundaryError::PerInvocationAuditMissing);
        }

        ExtensionQuotaPolicy::new(
            contract.quotas.cpu_limit_percent,
            contract.quotas.memory_limit_mib,
            contract.quotas.policy_eval_timeout_budget_ms,
            contract.quotas.hook_timeout_budget_ms,
        )?;

        let mut seen = HashSet::new();
        for kind in &contract.message_kinds {
            if !seen.insert(*kind) {
                return Err(ExtensionProcessBoundaryError::DuplicateIpcMessageKind(
                    *kind,
                ));
            }
        }

        let mut missing = Vec::new();
        for required in required_ipc_message_kinds() {
            if !seen.contains(required) {
                missing.push(required.as_str().to_string());
            }
        }
        if !missing.is_empty() {
            missing.sort();
            return Err(
                ExtensionProcessBoundaryError::MissingRequiredIpcMessageKinds(missing.join(", ")),
            );
        }

        Ok(())
    }

    pub fn evaluate_observation(
        contract: &ExtensionProcessBoundaryContract,
        observation: ExtensionInvocationObservation,
    ) -> Result<ExtensionExecutionReport, ExtensionProcessBoundaryError> {
        Self::verify_contract(contract)?;

        if observation.cpu_percent > 100 {
            return Err(ExtensionProcessBoundaryError::InvalidObservedCpuPercent {
                observed: observation.cpu_percent,
            });
        }
        if observation.elapsed_ms == 0 {
            return Err(ExtensionProcessBoundaryError::InvalidObservedElapsedMs);
        }

        let timeout_budget = if observation.hook == HookName::PolicyEval {
            contract.quotas.policy_eval_timeout_budget_ms
        } else {
            contract.quotas.hook_timeout_budget_ms
        };

        let mut kill_reasons = Vec::new();
        let mut deny_reasons = Vec::new();

        if !observation.process_boundary_healthy {
            kill_reasons.push("process boundary health probe failed".to_string());
        }
        if observation.network_egress_attempted && contract.sandbox.deny_network_egress {
            kill_reasons.push("network egress attempted under deny-by-default policy".to_string());
        }
        if observation.elapsed_ms > timeout_budget {
            if contract.sandbox.kill_on_timeout {
                kill_reasons.push(format!(
                    "elapsed {}ms exceeds timeout budget {}ms for hook `{}`",
                    observation.elapsed_ms,
                    timeout_budget,
                    observation.hook.as_str()
                ));
            } else {
                deny_reasons.push(format!(
                    "elapsed {}ms exceeds timeout budget {}ms for hook `{}`",
                    observation.elapsed_ms,
                    timeout_budget,
                    observation.hook.as_str()
                ));
            }
        }
        if observation.cpu_percent > contract.quotas.cpu_limit_percent {
            deny_reasons.push(format!(
                "cpu {}% exceeds limit {}%",
                observation.cpu_percent, contract.quotas.cpu_limit_percent
            ));
        }
        if observation.memory_mib > contract.quotas.memory_limit_mib {
            deny_reasons.push(format!(
                "memory {}MiB exceeds limit {}MiB",
                observation.memory_mib, contract.quotas.memory_limit_mib
            ));
        }

        let decision = if !kill_reasons.is_empty() {
            ExtensionExecutionDecision::KillWorker
        } else if !deny_reasons.is_empty() {
            ExtensionExecutionDecision::Deny
        } else {
            ExtensionExecutionDecision::Allow
        };

        let mut reasons = kill_reasons;
        reasons.extend(deny_reasons);

        Ok(ExtensionExecutionReport { decision, reasons })
    }

    pub fn export_to_json(
        contract: &ExtensionProcessBoundaryContract,
    ) -> Result<String, ExtensionProcessBoundaryError> {
        Self::verify_contract(contract)?;
        serde_json::to_string_pretty(contract)
            .map_err(|error| ExtensionProcessBoundaryError::Serialization(error.to_string()))
    }

    pub fn import_from_json(
        json: &str,
    ) -> Result<ExtensionProcessBoundaryContract, ExtensionProcessBoundaryError> {
        let contract = serde_json::from_str::<ExtensionProcessBoundaryContract>(json)
            .map_err(|error| ExtensionProcessBoundaryError::Deserialization(error.to_string()))?;
        Self::verify_contract(&contract)?;
        Ok(contract)
    }
}

pub fn render_extension_process_boundary_summary_markdown(
    contract: &ExtensionProcessBoundaryContract,
) -> String {
    let mut markdown = String::new();
    markdown.push_str("# Phase 04 Extension Process-Boundary Contract Summary\n\n");
    markdown.push_str(&format!("- format kind: `{}`\n", contract.format_kind));
    markdown.push_str(&format!(
        "- schema version: `{}`\n",
        contract.schema_version
    ));
    markdown.push_str(&format!("- ipc transport: `{}`\n", contract.ipc_transport));
    markdown.push_str(&format!(
        "- cpu limit: `{}`%\n",
        contract.quotas.cpu_limit_percent
    ));
    markdown.push_str(&format!(
        "- memory limit: `{} MiB`\n",
        contract.quotas.memory_limit_mib
    ));
    markdown.push_str(&format!(
        "- policy_eval timeout budget: `{}ms`\n",
        contract.quotas.policy_eval_timeout_budget_ms
    ));
    markdown.push_str(&format!(
        "- other-hook timeout budget: `{}ms`\n\n",
        contract.quotas.hook_timeout_budget_ms
    ));

    markdown.push_str("## Required IPC Message Kinds\n\n");
    let mut message_kinds = contract
        .message_kinds
        .iter()
        .map(|kind| kind.as_str())
        .collect::<Vec<_>>();
    message_kinds.sort();
    for kind in message_kinds {
        markdown.push_str(&format!("- `{kind}`\n"));
    }

    markdown.push_str("\n## Sandbox Policy\n\n");
    markdown.push_str(&format!(
        "- out_of_process_required: `{}`\n",
        contract.sandbox.out_of_process_required
    ));
    markdown.push_str(&format!(
        "- deny_network_egress: `{}`\n",
        contract.sandbox.deny_network_egress
    ));
    markdown.push_str(&format!(
        "- kill_on_timeout: `{}`\n",
        contract.sandbox.kill_on_timeout
    ));
    markdown.push_str(&format!(
        "- require_signed_packages: `{}`\n",
        contract.sandbox.require_signed_packages
    ));
    markdown.push_str(&format!(
        "- require_capability_grants: `{}`\n",
        contract.sandbox.require_capability_grants
    ));
    markdown.push_str(&format!(
        "- audit_each_invocation: `{}`\n",
        contract.sandbox.audit_each_invocation
    ));

    markdown
}

fn required_ipc_message_kinds() -> &'static [IpcMessageKind] {
    &[
        IpcMessageKind::InvokeHook,
        IpcMessageKind::HookResult,
        IpcMessageKind::Heartbeat,
        IpcMessageKind::Shutdown,
        IpcMessageKind::AuditEvent,
    ]
}

#[cfg(test)]
mod tests {
    use super::{
        ExtensionExecutionDecision, ExtensionInvocationObservation, ExtensionProcessBoundaryError,
        ExtensionProcessBoundaryFormat, IpcMessageKind,
    };
    use crate::domain::hook_lifecycle::HookName;

    #[test]
    fn default_contract_verifies() {
        let contract = ExtensionProcessBoundaryFormat::default_contract();
        ExtensionProcessBoundaryFormat::verify_contract(&contract).expect("default contract");
    }

    #[test]
    fn contract_rejects_missing_required_ipc_message_kind() {
        let mut contract = ExtensionProcessBoundaryFormat::default_contract();
        contract
            .message_kinds
            .retain(|kind| *kind != IpcMessageKind::AuditEvent);

        let err = ExtensionProcessBoundaryFormat::verify_contract(&contract)
            .expect_err("missing required kind");
        assert!(matches!(
            err,
            ExtensionProcessBoundaryError::MissingRequiredIpcMessageKinds(_)
        ));
    }

    #[test]
    fn evaluator_kills_worker_on_timeout_or_network_egress() {
        let contract = ExtensionProcessBoundaryFormat::default_contract();
        let report = ExtensionProcessBoundaryFormat::evaluate_observation(
            &contract,
            ExtensionInvocationObservation {
                hook: HookName::PolicyEval,
                cpu_percent: 12,
                memory_mib: 32,
                elapsed_ms: 300,
                network_egress_attempted: true,
                process_boundary_healthy: true,
            },
        )
        .expect("evaluation report");
        assert_eq!(report.decision, ExtensionExecutionDecision::KillWorker);
        assert!(report
            .reasons
            .iter()
            .any(|reason| reason.contains("network egress attempted")));
        assert!(report
            .reasons
            .iter()
            .any(|reason| reason.contains("timeout budget")));
    }

    #[test]
    fn evaluator_denies_when_resource_caps_are_exceeded() {
        let contract = ExtensionProcessBoundaryFormat::default_contract();
        let report = ExtensionProcessBoundaryFormat::evaluate_observation(
            &contract,
            ExtensionInvocationObservation {
                hook: HookName::PostAuth,
                cpu_percent: 45,
                memory_mib: 256,
                elapsed_ms: 400,
                network_egress_attempted: false,
                process_boundary_healthy: true,
            },
        )
        .expect("evaluation report");
        assert_eq!(report.decision, ExtensionExecutionDecision::Deny);
        assert!(report.reasons.iter().any(|reason| reason.contains("cpu")));
        assert!(report
            .reasons
            .iter()
            .any(|reason| reason.contains("memory")));
    }
}

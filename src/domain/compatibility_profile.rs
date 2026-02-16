use std::collections::HashMap;

pub const REQUIRED_P0_PASS_RATE_BPS: u16 = 10_000;
pub const REQUIRED_TIER1_PASS_RATE_BPS: u16 = 9_800;
pub const COMPATIBILITY_SHIM_MINOR_WINDOW: u8 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CompatibilityPriority {
    P0,
    P1,
    Tier1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CompatibilitySurface {
    Cli,
    ControlApi,
    DomainBinding,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CompatibilityStatus {
    Parity,
    ParityWithDelta,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KnownDeltaId {
    StatusDefaultOutputMode,
    TokenLifecycleApiSurface,
    CustomDomainBindingFlow,
}

impl KnownDeltaId {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::StatusDefaultOutputMode => "status-default-output-mode",
            Self::TokenLifecycleApiSurface => "token-lifecycle-api-surface",
            Self::CustomDomainBindingFlow => "custom-domain-binding-flow",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CompatibilityWorkflow {
    CliLogin,
    CliHttp,
    CliTcp,
    CliStatus,
    CliLogout,
    ApiTunnelCreate,
    ApiTunnelList,
    ApiTunnelDelete,
    ApiTokenLifecycle,
    DomainSharedWildcardBinding,
    DomainCustomBinding,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkflowCompatibility {
    pub workflow: CompatibilityWorkflow,
    pub priority: CompatibilityPriority,
    pub surface: CompatibilitySurface,
    pub status: CompatibilityStatus,
    pub known_delta: Option<KnownDeltaId>,
    pub notes: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownDelta {
    pub id: KnownDeltaId,
    pub summary: &'static str,
    pub impact: &'static str,
    pub mitigation: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkflowVerification {
    pub workflow: CompatibilityWorkflow,
    pub passed: bool,
}

impl WorkflowVerification {
    pub fn pass(workflow: CompatibilityWorkflow) -> Self {
        Self {
            workflow,
            passed: true,
        }
    }

    pub fn fail(workflow: CompatibilityWorkflow) -> Self {
        Self {
            workflow,
            passed: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompatibilityGateReport {
    pub p0_pass_rate_bps: u16,
    pub tier1_pass_rate_bps: u16,
    pub p0_gate_passed: bool,
    pub tier1_gate_passed: bool,
    pub gate_passed: bool,
    pub missing_or_failed: Vec<CompatibilityWorkflow>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompatibilityProfile {
    version: &'static str,
    workflows: Vec<WorkflowCompatibility>,
    known_deltas: Vec<KnownDelta>,
}

impl CompatibilityProfile {
    pub fn tier1_v1() -> Self {
        Self {
            version: "tier1-v1",
            workflows: vec![
                WorkflowCompatibility {
                    workflow: CompatibilityWorkflow::CliLogin,
                    priority: CompatibilityPriority::P0,
                    surface: CompatibilitySurface::Cli,
                    status: CompatibilityStatus::Parity,
                    known_delta: None,
                    notes: "Token-based login flow is command-compatible.",
                },
                WorkflowCompatibility {
                    workflow: CompatibilityWorkflow::CliHttp,
                    priority: CompatibilityPriority::P0,
                    surface: CompatibilitySurface::Cli,
                    status: CompatibilityStatus::Parity,
                    known_delta: None,
                    notes: "HTTP tunnel command flow and primary flags are compatible.",
                },
                WorkflowCompatibility {
                    workflow: CompatibilityWorkflow::CliTcp,
                    priority: CompatibilityPriority::P0,
                    surface: CompatibilitySurface::Cli,
                    status: CompatibilityStatus::Parity,
                    known_delta: None,
                    notes: "TCP tunnel command flow and primary flags are compatible.",
                },
                WorkflowCompatibility {
                    workflow: CompatibilityWorkflow::CliStatus,
                    priority: CompatibilityPriority::P0,
                    surface: CompatibilitySurface::Cli,
                    status: CompatibilityStatus::ParityWithDelta,
                    known_delta: Some(KnownDeltaId::StatusDefaultOutputMode),
                    notes: "Default output is machine-readable plain mode; live view is opt-in via --live.",
                },
                WorkflowCompatibility {
                    workflow: CompatibilityWorkflow::CliLogout,
                    priority: CompatibilityPriority::P0,
                    surface: CompatibilitySurface::Cli,
                    status: CompatibilityStatus::Parity,
                    known_delta: None,
                    notes: "Credential removal/logout flow is command-compatible.",
                },
                WorkflowCompatibility {
                    workflow: CompatibilityWorkflow::ApiTunnelCreate,
                    priority: CompatibilityPriority::P1,
                    surface: CompatibilitySurface::ControlApi,
                    status: CompatibilityStatus::Parity,
                    known_delta: None,
                    notes: "Create tunnel contract is available at /v1/tunnels.",
                },
                WorkflowCompatibility {
                    workflow: CompatibilityWorkflow::ApiTunnelList,
                    priority: CompatibilityPriority::P1,
                    surface: CompatibilitySurface::ControlApi,
                    status: CompatibilityStatus::Parity,
                    known_delta: None,
                    notes: "List tunnel contract is available at /v1/tunnels.",
                },
                WorkflowCompatibility {
                    workflow: CompatibilityWorkflow::ApiTunnelDelete,
                    priority: CompatibilityPriority::P1,
                    surface: CompatibilitySurface::ControlApi,
                    status: CompatibilityStatus::Parity,
                    known_delta: None,
                    notes: "Delete tunnel contract is available at /v1/tunnels/:tunnel_id.",
                },
                WorkflowCompatibility {
                    workflow: CompatibilityWorkflow::ApiTokenLifecycle,
                    priority: CompatibilityPriority::P1,
                    surface: CompatibilitySurface::ControlApi,
                    status: CompatibilityStatus::ParityWithDelta,
                    known_delta: Some(KnownDeltaId::TokenLifecycleApiSurface),
                    notes: "Token validate is stable; full token lifecycle API parity is tracked as a follow-on.",
                },
                WorkflowCompatibility {
                    workflow: CompatibilityWorkflow::DomainSharedWildcardBinding,
                    priority: CompatibilityPriority::Tier1,
                    surface: CompatibilitySurface::DomainBinding,
                    status: CompatibilityStatus::Parity,
                    known_delta: None,
                    notes: "Shared wildcard domain binding flow is supported.",
                },
                WorkflowCompatibility {
                    workflow: CompatibilityWorkflow::DomainCustomBinding,
                    priority: CompatibilityPriority::Tier1,
                    surface: CompatibilitySurface::DomainBinding,
                    status: CompatibilityStatus::ParityWithDelta,
                    known_delta: Some(KnownDeltaId::CustomDomainBindingFlow),
                    notes: "Custom domain onboarding remains a managed migration path.",
                },
            ],
            known_deltas: vec![
                KnownDelta {
                    id: KnownDeltaId::StatusDefaultOutputMode,
                    summary: "Status command defaults to plain output mode.",
                    impact: "Interactive dashboard requires explicit --live.",
                    mitigation:
                        "Update CLI runbooks and automation to use plain mode by default and --live for interactive debugging.",
                },
                KnownDelta {
                    id: KnownDeltaId::TokenLifecycleApiSurface,
                    summary: "Token lifecycle API shape is not yet fully aligned.",
                    impact: "Automations that depend on ngrok-native token lifecycle endpoints require mapping.",
                    mitigation:
                        "Use /v1/tokens/validate for auth checks and follow migration guidance for lifecycle operations.",
                },
                KnownDelta {
                    id: KnownDeltaId::CustomDomainBindingFlow,
                    summary: "Custom domain binding remains a migration-track workflow.",
                    impact: "Operators should use shared wildcard endpoints until custom-domain onboarding is enabled.",
                    mitigation:
                        "Follow endpoint strategy guidance and keep compatibility shim mappings during migration.",
                },
            ],
        }
    }

    pub fn version(&self) -> &'static str {
        self.version
    }

    pub fn workflows(&self) -> &[WorkflowCompatibility] {
        &self.workflows
    }

    pub fn known_deltas(&self) -> &[KnownDelta] {
        &self.known_deltas
    }

    pub fn compatibility_shim_minor_window(&self) -> u8 {
        COMPATIBILITY_SHIM_MINOR_WINDOW
    }

    pub fn evaluate_tier1_gate(
        &self,
        verifications: &[WorkflowVerification],
    ) -> CompatibilityGateReport {
        let verification_map: HashMap<CompatibilityWorkflow, bool> = verifications
            .iter()
            .map(|verification| (verification.workflow, verification.passed))
            .collect();

        let p0_workflows = self
            .workflows
            .iter()
            .filter(|workflow| matches!(workflow.priority, CompatibilityPriority::P0))
            .map(|workflow| workflow.workflow)
            .collect::<Vec<_>>();
        let tier1_workflows = self
            .workflows
            .iter()
            .map(|workflow| workflow.workflow)
            .collect::<Vec<_>>();

        let p0_passed = p0_workflows
            .iter()
            .filter(|workflow| verification_map.get(workflow).copied().unwrap_or(false))
            .count();
        let tier1_passed = tier1_workflows
            .iter()
            .filter(|workflow| verification_map.get(workflow).copied().unwrap_or(false))
            .count();

        let p0_pass_rate_bps = pass_rate_bps(p0_passed, p0_workflows.len());
        let tier1_pass_rate_bps = pass_rate_bps(tier1_passed, tier1_workflows.len());
        let p0_gate_passed = p0_pass_rate_bps >= REQUIRED_P0_PASS_RATE_BPS;
        let tier1_gate_passed = tier1_pass_rate_bps >= REQUIRED_TIER1_PASS_RATE_BPS;
        let gate_passed = p0_gate_passed && tier1_gate_passed;
        let missing_or_failed = tier1_workflows
            .into_iter()
            .filter(|workflow| !verification_map.get(workflow).copied().unwrap_or(false))
            .collect::<Vec<_>>();

        CompatibilityGateReport {
            p0_pass_rate_bps,
            tier1_pass_rate_bps,
            p0_gate_passed,
            tier1_gate_passed,
            gate_passed,
            missing_or_failed,
        }
    }
}

fn pass_rate_bps(passed: usize, total: usize) -> u16 {
    if total == 0 {
        return 0;
    }
    ((passed.saturating_mul(10_000)) / total) as u16
}

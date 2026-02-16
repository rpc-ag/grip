use crate::domain::compatibility_profile::KnownDeltaId;
use std::collections::{HashMap, HashSet};
use thiserror::Error;

pub const MIGRATION_CONFIG_SCHEMA_VERSION: &str = "v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TunnelProtocol {
    Http,
    Tcp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NgrokTunnelConfig {
    pub name: String,
    pub protocol: TunnelProtocol,
    pub destination_port: u16,
    pub custom_domain: Option<String>,
}

impl NgrokTunnelConfig {
    pub fn new(
        name: impl AsRef<str>,
        protocol: TunnelProtocol,
        destination_port: u16,
        custom_domain: Option<impl AsRef<str>>,
    ) -> Result<Self, MigrationAssistantError> {
        let name = validate_tunnel_name(name.as_ref())?.to_string();
        if destination_port == 0 {
            return Err(MigrationAssistantError::InvalidDestinationPort { tunnel_name: name });
        }

        let custom_domain = custom_domain
            .map(|domain| validate_custom_domain(domain.as_ref()))
            .transpose()?;

        Ok(Self {
            name,
            protocol,
            destination_port,
            custom_domain,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NgrokConfig {
    pub tunnels: Vec<NgrokTunnelConfig>,
}

impl NgrokConfig {
    pub fn new(tunnels: Vec<NgrokTunnelConfig>) -> Result<Self, MigrationAssistantError> {
        let mut names = HashSet::new();
        for tunnel in &tunnels {
            if !names.insert(tunnel.name.clone()) {
                return Err(MigrationAssistantError::DuplicateTunnelName {
                    tunnel_name: tunnel.name.clone(),
                });
            }
        }
        Ok(Self { tunnels })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EndpointBinding {
    SharedWildcard,
    CustomDomain(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GripTunnelConfig {
    pub name: String,
    pub protocol: TunnelProtocol,
    pub destination_port: u16,
    pub endpoint_binding: EndpointBinding,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GripConfig {
    pub schema_version: String,
    pub tunnels: Vec<GripTunnelConfig>,
}

impl GripConfig {
    pub fn new(tunnels: Vec<GripTunnelConfig>) -> Self {
        Self {
            schema_version: MIGRATION_CONFIG_SCHEMA_VERSION.to_string(),
            tunnels,
        }
    }
}

impl Default for GripConfig {
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MigrationAssistantConfig {
    pub allow_custom_domains: bool,
}

impl Default for MigrationAssistantConfig {
    fn default() -> Self {
        Self {
            allow_custom_domains: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MigrationDeltaScope {
    Global,
    Tunnel { tunnel_name: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationDelta {
    pub delta_id: KnownDeltaId,
    pub scope: MigrationDeltaScope,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationPlan {
    pub target_config: GripConfig,
    pub deltas: Vec<MigrationDelta>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MigrationChangeSummary {
    pub added: usize,
    pub updated: usize,
    pub removed: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationDryRunReport {
    pub target_config: GripConfig,
    pub deltas: Vec<MigrationDelta>,
    pub change_summary: MigrationChangeSummary,
    pub would_mutate_target: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum MigrationAssistantError {
    #[error("tunnel name must be non-empty")]
    InvalidTunnelName,
    #[error("tunnel `{tunnel_name}` has an invalid destination port (must be > 0)")]
    InvalidDestinationPort { tunnel_name: String },
    #[error("duplicate tunnel name `{tunnel_name}` in source config")]
    DuplicateTunnelName { tunnel_name: String },
    #[error("custom domain `{custom_domain}` is invalid")]
    InvalidCustomDomain { custom_domain: String },
}

#[derive(Debug, Clone)]
pub struct MigrationAssistant {
    config: MigrationAssistantConfig,
}

impl MigrationAssistant {
    pub fn new(config: MigrationAssistantConfig) -> Self {
        Self { config }
    }

    pub fn config(&self) -> MigrationAssistantConfig {
        self.config
    }

    pub fn translate(
        &self,
        source: &NgrokConfig,
    ) -> Result<MigrationPlan, MigrationAssistantError> {
        let mut seen_names = HashSet::new();
        let mut target_tunnels = Vec::with_capacity(source.tunnels.len());
        let mut deltas = baseline_deltas();

        for source_tunnel in &source.tunnels {
            if !seen_names.insert(source_tunnel.name.clone()) {
                return Err(MigrationAssistantError::DuplicateTunnelName {
                    tunnel_name: source_tunnel.name.clone(),
                });
            }

            let endpoint_binding = match &source_tunnel.custom_domain {
                Some(custom_domain) => {
                    validate_custom_domain(custom_domain)?;
                    if self.config.allow_custom_domains {
                        EndpointBinding::CustomDomain(custom_domain.clone())
                    } else {
                        deltas.push(MigrationDelta {
                            delta_id: KnownDeltaId::CustomDomainBindingFlow,
                            scope: MigrationDeltaScope::Tunnel {
                                tunnel_name: source_tunnel.name.clone(),
                            },
                            message: format!(
                                "custom domain `{custom_domain}` for tunnel `{}` maps to shared wildcard until custom-domain migration is enabled",
                                source_tunnel.name
                            ),
                        });
                        EndpointBinding::SharedWildcard
                    }
                }
                None => EndpointBinding::SharedWildcard,
            };

            target_tunnels.push(GripTunnelConfig {
                name: source_tunnel.name.clone(),
                protocol: source_tunnel.protocol,
                destination_port: source_tunnel.destination_port,
                endpoint_binding,
            });
        }

        Ok(MigrationPlan {
            target_config: GripConfig::new(target_tunnels),
            deltas,
        })
    }

    pub fn dry_run_validate(
        &self,
        source: &NgrokConfig,
        current_target: &GripConfig,
    ) -> Result<MigrationDryRunReport, MigrationAssistantError> {
        let plan = self.translate(source)?;
        let change_summary = summarize_change(current_target, &plan.target_config);
        let would_mutate_target =
            change_summary.added > 0 || change_summary.updated > 0 || change_summary.removed > 0;

        Ok(MigrationDryRunReport {
            target_config: plan.target_config,
            deltas: plan.deltas,
            change_summary,
            would_mutate_target,
        })
    }
}

impl Default for MigrationAssistant {
    fn default() -> Self {
        Self::new(MigrationAssistantConfig::default())
    }
}

fn baseline_deltas() -> Vec<MigrationDelta> {
    vec![
        MigrationDelta {
            delta_id: KnownDeltaId::StatusDefaultOutputMode,
            scope: MigrationDeltaScope::Global,
            message: "status output defaults to machine-readable plain mode; use --live for interactive mode".to_string(),
        },
        MigrationDelta {
            delta_id: KnownDeltaId::TokenLifecycleApiSurface,
            scope: MigrationDeltaScope::Global,
            message: "token lifecycle APIs may require migration mapping for ngrok-native automation".to_string(),
        },
    ]
}

fn summarize_change(
    current_target: &GripConfig,
    proposed_target: &GripConfig,
) -> MigrationChangeSummary {
    let current_by_name = current_target
        .tunnels
        .iter()
        .map(|tunnel| (tunnel.name.clone(), tunnel))
        .collect::<HashMap<_, _>>();
    let proposed_by_name = proposed_target
        .tunnels
        .iter()
        .map(|tunnel| (tunnel.name.clone(), tunnel))
        .collect::<HashMap<_, _>>();

    let mut summary = MigrationChangeSummary::default();

    for (name, proposed) in &proposed_by_name {
        match current_by_name.get(name) {
            None => summary.added += 1,
            Some(current) if *current != *proposed => summary.updated += 1,
            _ => {}
        }
    }

    for name in current_by_name.keys() {
        if !proposed_by_name.contains_key(name) {
            summary.removed += 1;
        }
    }

    summary
}

fn validate_tunnel_name(name: &str) -> Result<&str, MigrationAssistantError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(MigrationAssistantError::InvalidTunnelName);
    }
    Ok(name)
}

fn validate_custom_domain(domain: &str) -> Result<String, MigrationAssistantError> {
    let normalized = domain.trim();
    if normalized.is_empty() || normalized.contains(char::is_whitespace) {
        return Err(MigrationAssistantError::InvalidCustomDomain {
            custom_domain: domain.to_string(),
        });
    }
    Ok(normalized.to_string())
}

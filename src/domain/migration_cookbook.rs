use crate::domain::import_export_format::{ImportExportFormat, ImportExportFormatError};
use crate::domain::migration_assistant::{
    GripConfig, GripTunnelConfig, MigrationAssistant, MigrationAssistantConfig,
    MigrationAssistantError, MigrationDeltaScope, MigrationDryRunReport, NgrokConfig,
    NgrokTunnelConfig, TunnelProtocol,
};
use thiserror::Error;

pub const SINGLE_TENANT_SCENARIO_ID: &str = "single-tenant";
pub const MULTI_TENANT_SCENARIO_ID: &str = "multi-tenant";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationCookbookScenario {
    pub scenario_id: String,
    pub operator_profile: String,
    pub source: NgrokConfig,
    pub current_target: GripConfig,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationCookbookOutcome {
    pub scenario: MigrationCookbookScenario,
    pub dry_run_report: MigrationDryRunReport,
    pub export_bundle_json: String,
}

impl MigrationCookbookOutcome {
    pub fn has_tunnel_scoped_custom_domain_delta(&self) -> bool {
        self.dry_run_report.deltas.iter().any(|delta| {
            matches!(delta.scope, MigrationDeltaScope::Tunnel { .. })
                && delta.delta_id.as_str() == "custom-domain-binding-flow"
        })
    }
}

#[derive(Debug, Error)]
pub enum MigrationCookbookError {
    #[error(transparent)]
    MigrationAssistant(#[from] MigrationAssistantError),
    #[error(transparent)]
    ImportExportFormat(#[from] ImportExportFormatError),
}

pub fn single_tenant_scenario() -> Result<MigrationCookbookScenario, MigrationCookbookError> {
    let source = NgrokConfig::new(vec![
        NgrokTunnelConfig::new("web", TunnelProtocol::Http, 3000, None::<&str>)?,
        NgrokTunnelConfig::new("db", TunnelProtocol::Tcp, 5432, None::<&str>)?,
    ])?;
    let current_target = GripConfig::default();

    Ok(MigrationCookbookScenario {
        scenario_id: SINGLE_TENANT_SCENARIO_ID.to_string(),
        operator_profile: "single-tenant operator".to_string(),
        source,
        current_target,
        summary: "Translate one app service and one database tunnel, then export a schema-versioned bundle."
            .to_string(),
    })
}

pub fn multi_tenant_scenario() -> Result<MigrationCookbookScenario, MigrationCookbookError> {
    let source = NgrokConfig::new(vec![
        NgrokTunnelConfig::new(
            "tenant-a-api",
            TunnelProtocol::Http,
            8081,
            Some("tenant-a.example.com"),
        )?,
        NgrokTunnelConfig::new(
            "tenant-b-api",
            TunnelProtocol::Http,
            8082,
            Some("tenant-b.example.com"),
        )?,
        NgrokTunnelConfig::new("shared-metrics", TunnelProtocol::Tcp, 9100, None::<&str>)?,
    ])?;
    let current_target = GripConfig::new(vec![
        GripTunnelConfig {
            name: "tenant-a-api".to_string(),
            protocol: TunnelProtocol::Http,
            destination_port: 8080,
            endpoint_binding: crate::domain::migration_assistant::EndpointBinding::SharedWildcard,
        },
        GripTunnelConfig {
            name: "legacy-admin".to_string(),
            protocol: TunnelProtocol::Tcp,
            destination_port: 9443,
            endpoint_binding: crate::domain::migration_assistant::EndpointBinding::SharedWildcard,
        },
    ]);

    Ok(MigrationCookbookScenario {
        scenario_id: MULTI_TENANT_SCENARIO_ID.to_string(),
        operator_profile: "multi-tenant operator".to_string(),
        source,
        current_target,
        summary:
            "Run dry-run migration for two tenant-facing HTTP tunnels and one shared service while preserving no-mutate behavior."
                .to_string(),
    })
}

pub fn run_cookbook_example(
    scenario: &MigrationCookbookScenario,
) -> Result<MigrationCookbookOutcome, MigrationCookbookError> {
    let assistant = MigrationAssistant::new(MigrationAssistantConfig {
        allow_custom_domains: false,
    });
    let dry_run_report = assistant.dry_run_validate(&scenario.source, &scenario.current_target)?;
    let export_bundle_json = ImportExportFormat::export_to_json(&dry_run_report.target_config)?;

    Ok(MigrationCookbookOutcome {
        scenario: scenario.clone(),
        dry_run_report,
        export_bundle_json,
    })
}

pub fn cookbook_examples() -> Result<Vec<MigrationCookbookOutcome>, MigrationCookbookError> {
    let single = single_tenant_scenario()?;
    let multi = multi_tenant_scenario()?;
    Ok(vec![
        run_cookbook_example(&single)?,
        run_cookbook_example(&multi)?,
    ])
}

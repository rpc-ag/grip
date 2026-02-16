use grip::domain::compatibility_profile::KnownDeltaId;
use grip::domain::migration_assistant::{
    EndpointBinding, GripConfig, GripTunnelConfig, MigrationAssistant, MigrationAssistantConfig,
    MigrationAssistantError, MigrationDeltaScope, NgrokConfig, NgrokTunnelConfig, TunnelProtocol,
};

#[test]
fn migration_assistant_translates_core_config_fields_for_http_and_tcp_tunnels() {
    let source = NgrokConfig::new(vec![
        NgrokTunnelConfig::new("app-http", TunnelProtocol::Http, 3000, None::<&str>)
            .expect("http tunnel"),
        NgrokTunnelConfig::new("app-tcp", TunnelProtocol::Tcp, 5432, None::<&str>)
            .expect("tcp tunnel"),
    ])
    .expect("source config");

    let plan = MigrationAssistant::default()
        .translate(&source)
        .expect("translation plan");

    assert_eq!(plan.target_config.schema_version, "v1");
    assert_eq!(plan.target_config.tunnels.len(), 2);
    assert_eq!(
        plan.target_config.tunnels[0].endpoint_binding,
        EndpointBinding::SharedWildcard
    );
    assert_eq!(
        plan.target_config.tunnels[1].endpoint_binding,
        EndpointBinding::SharedWildcard
    );
    assert!(plan
        .deltas
        .iter()
        .any(|delta| delta.delta_id == KnownDeltaId::StatusDefaultOutputMode));
    assert!(plan
        .deltas
        .iter()
        .any(|delta| delta.delta_id == KnownDeltaId::TokenLifecycleApiSurface));
}

#[test]
fn migration_assistant_dry_run_reports_custom_domain_delta_without_mutating_target() {
    let source = NgrokConfig::new(vec![
        NgrokTunnelConfig::new("api", TunnelProtocol::Http, 8080, Some("api.example.com"))
            .expect("api tunnel"),
        NgrokTunnelConfig::new("db", TunnelProtocol::Tcp, 5432, None::<&str>).expect("db tunnel"),
    ])
    .expect("source config");

    let current_target = GripConfig::new(vec![GripTunnelConfig {
        name: "db".to_string(),
        protocol: TunnelProtocol::Tcp,
        destination_port: 15432,
        endpoint_binding: EndpointBinding::SharedWildcard,
    }]);
    let before = current_target.clone();

    let report = MigrationAssistant::new(MigrationAssistantConfig {
        allow_custom_domains: false,
    })
    .dry_run_validate(&source, &current_target)
    .expect("dry run report");

    assert_eq!(current_target, before);
    assert!(report.would_mutate_target);
    assert_eq!(report.change_summary.added, 1);
    assert_eq!(report.change_summary.updated, 1);
    assert_eq!(report.change_summary.removed, 0);
    assert!(report.deltas.iter().any(|delta| {
        delta.delta_id == KnownDeltaId::CustomDomainBindingFlow
            && matches!(
                delta.scope,
                MigrationDeltaScope::Tunnel { ref tunnel_name } if tunnel_name == "api"
            )
    }));

    let api_tunnel = report
        .target_config
        .tunnels
        .iter()
        .find(|tunnel| tunnel.name == "api")
        .expect("translated api tunnel");
    assert_eq!(api_tunnel.endpoint_binding, EndpointBinding::SharedWildcard);
}

#[test]
fn migration_assistant_rejects_invalid_inputs_and_duplicate_names() {
    let blank_name = NgrokTunnelConfig::new("   ", TunnelProtocol::Http, 8080, None::<&str>);
    assert!(matches!(
        blank_name,
        Err(MigrationAssistantError::InvalidTunnelName)
    ));

    let zero_port = NgrokTunnelConfig::new("api", TunnelProtocol::Http, 0, None::<&str>);
    assert!(matches!(
        zero_port,
        Err(MigrationAssistantError::InvalidDestinationPort { .. })
    ));

    let invalid_domain =
        NgrokTunnelConfig::new("api", TunnelProtocol::Http, 8080, Some("api example.com"));
    assert!(matches!(
        invalid_domain,
        Err(MigrationAssistantError::InvalidCustomDomain { .. })
    ));

    let duplicate = NgrokConfig::new(vec![
        NgrokTunnelConfig::new("dup", TunnelProtocol::Http, 8080, None::<&str>).expect("dup1"),
        NgrokTunnelConfig::new("dup", TunnelProtocol::Tcp, 8081, None::<&str>).expect("dup2"),
    ]);
    assert!(matches!(
        duplicate,
        Err(MigrationAssistantError::DuplicateTunnelName { .. })
    ));
}

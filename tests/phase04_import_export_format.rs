use grip::domain::import_export_format::{
    ExportEndpointBinding, ExportEndpointBindingKind, ExportTunnelProtocol, ExportTunnelRecord,
    ForwardCompatibilityNote, ImportExportBundle, ImportExportFormat, ImportExportFormatError,
    CURRENT_SCHEMA_VERSION_TAG, IMPORT_EXPORT_FORMAT_KIND,
};
use grip::domain::migration_assistant::{
    EndpointBinding, GripConfig, GripTunnelConfig, TunnelProtocol, MIGRATION_CONFIG_SCHEMA_VERSION,
};
use serde_json::json;
use std::collections::HashMap;

fn sample_config() -> GripConfig {
    GripConfig::new(vec![
        GripTunnelConfig {
            name: "api".to_string(),
            protocol: TunnelProtocol::Http,
            destination_port: 8080,
            endpoint_binding: EndpointBinding::SharedWildcard,
        },
        GripTunnelConfig {
            name: "db".to_string(),
            protocol: TunnelProtocol::Tcp,
            destination_port: 5432,
            endpoint_binding: EndpointBinding::CustomDomain("db.example.com".to_string()),
        },
    ])
}

#[test]
fn import_export_roundtrip_preserves_schema_and_tunnel_data() {
    let config = sample_config();
    let json = ImportExportFormat::export_to_json(&config).expect("export json");
    let imported = ImportExportFormat::import_from_json(&json).expect("import json");

    assert_eq!(imported.config, config);
    assert!(imported.notes.is_empty());

    let bundle: ImportExportBundle = serde_json::from_str(&json).expect("bundle decode");
    assert_eq!(bundle.format_kind, IMPORT_EXPORT_FORMAT_KIND);
    assert_eq!(bundle.schema_version, CURRENT_SCHEMA_VERSION_TAG);
    assert_eq!(
        bundle.config_schema_version,
        MIGRATION_CONFIG_SCHEMA_VERSION
    );
}

#[test]
fn import_bundle_accepts_forward_compatible_minor_and_emits_notes_for_extensions() {
    let mut extensions = HashMap::new();
    extensions.insert("x-new-flag".to_string(), json!(true));
    extensions.insert("x-route-metadata".to_string(), json!({"route":"edge-a"}));

    let bundle = ImportExportBundle {
        format_kind: IMPORT_EXPORT_FORMAT_KIND.to_string(),
        schema_version: "v1.3".to_string(),
        config_schema_version: "v2".to_string(),
        tunnels: vec![ExportTunnelRecord {
            name: "api".to_string(),
            protocol: ExportTunnelProtocol::Http,
            destination_port: 3000,
            endpoint_binding: ExportEndpointBinding {
                kind: ExportEndpointBindingKind::SharedWildcard,
                custom_domain: None,
            },
        }],
        extensions,
    };

    let imported = ImportExportFormat::import_bundle(bundle).expect("forward-compatible import");
    assert_eq!(imported.config.schema_version, "v2");
    assert_eq!(imported.config.tunnels.len(), 1);
    assert!(imported
        .notes
        .contains(&ForwardCompatibilityNote::NewerSchemaMinorVersion {
            imported: "v1.3".to_string(),
            supported: CURRENT_SCHEMA_VERSION_TAG.to_string(),
        }));
    assert!(imported
        .notes
        .contains(&ForwardCompatibilityNote::NewerConfigSchemaVersion {
            imported: "v2".to_string(),
            supported: MIGRATION_CONFIG_SCHEMA_VERSION.to_string(),
        }));
    assert!(imported
        .notes
        .contains(&ForwardCompatibilityNote::IgnoredExtensionField {
            field: "x-new-flag".to_string()
        }));
    assert!(imported
        .notes
        .contains(&ForwardCompatibilityNote::IgnoredExtensionField {
            field: "x-route-metadata".to_string()
        }));
}

#[test]
fn import_bundle_rejects_major_mismatch_and_invalid_endpoint_binding() {
    let unsupported_major = ImportExportBundle {
        format_kind: IMPORT_EXPORT_FORMAT_KIND.to_string(),
        schema_version: "v2.0".to_string(),
        config_schema_version: MIGRATION_CONFIG_SCHEMA_VERSION.to_string(),
        tunnels: vec![],
        extensions: HashMap::new(),
    };
    assert!(matches!(
        ImportExportFormat::import_bundle(unsupported_major),
        Err(ImportExportFormatError::UnsupportedSchemaMajorVersion {
            imported: 2,
            supported: 1
        })
    ));

    let invalid_binding = ImportExportBundle {
        format_kind: IMPORT_EXPORT_FORMAT_KIND.to_string(),
        schema_version: CURRENT_SCHEMA_VERSION_TAG.to_string(),
        config_schema_version: MIGRATION_CONFIG_SCHEMA_VERSION.to_string(),
        tunnels: vec![ExportTunnelRecord {
            name: "db".to_string(),
            protocol: ExportTunnelProtocol::Tcp,
            destination_port: 5432,
            endpoint_binding: ExportEndpointBinding {
                kind: ExportEndpointBindingKind::CustomDomain,
                custom_domain: None,
            },
        }],
        extensions: HashMap::new(),
    };
    assert!(matches!(
        ImportExportFormat::import_bundle(invalid_binding),
        Err(ImportExportFormatError::InvalidEndpointBinding { .. })
    ));
}

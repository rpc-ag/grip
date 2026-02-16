use crate::domain::migration_assistant::{
    EndpointBinding, GripConfig, GripTunnelConfig, TunnelProtocol, MIGRATION_CONFIG_SCHEMA_VERSION,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use thiserror::Error;

pub const IMPORT_EXPORT_FORMAT_KIND: &str = "grip.migration.import_export";
pub const CURRENT_SCHEMA_MAJOR: u16 = 1;
pub const CURRENT_SCHEMA_MINOR: u16 = 0;
pub const CURRENT_SCHEMA_VERSION_TAG: &str = "v1.0";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImportExportSchemaVersion {
    pub major: u16,
    pub minor: u16,
}

impl ImportExportSchemaVersion {
    pub const fn current() -> Self {
        Self {
            major: CURRENT_SCHEMA_MAJOR,
            minor: CURRENT_SCHEMA_MINOR,
        }
    }

    pub fn parse(tag: &str) -> Result<Self, ImportExportFormatError> {
        let trimmed = tag.trim();
        let Some(without_prefix) = trimmed.strip_prefix('v') else {
            return Err(ImportExportFormatError::InvalidSchemaVersionTag {
                tag: trimmed.to_string(),
            });
        };

        let mut parts = without_prefix.split('.');
        let major = parts
            .next()
            .ok_or_else(|| ImportExportFormatError::InvalidSchemaVersionTag {
                tag: trimmed.to_string(),
            })?
            .parse::<u16>()
            .map_err(|_| ImportExportFormatError::InvalidSchemaVersionTag {
                tag: trimmed.to_string(),
            })?;
        let minor = parts
            .next()
            .ok_or_else(|| ImportExportFormatError::InvalidSchemaVersionTag {
                tag: trimmed.to_string(),
            })?
            .parse::<u16>()
            .map_err(|_| ImportExportFormatError::InvalidSchemaVersionTag {
                tag: trimmed.to_string(),
            })?;

        if parts.next().is_some() {
            return Err(ImportExportFormatError::InvalidSchemaVersionTag {
                tag: trimmed.to_string(),
            });
        }

        Ok(Self { major, minor })
    }

    pub fn to_tag(self) -> String {
        format!("v{}.{}", self.major, self.minor)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportTunnelProtocol {
    Http,
    Tcp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportEndpointBindingKind {
    SharedWildcard,
    CustomDomain,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportEndpointBinding {
    pub kind: ExportEndpointBindingKind,
    #[serde(default)]
    pub custom_domain: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportTunnelRecord {
    pub name: String,
    pub protocol: ExportTunnelProtocol,
    pub destination_port: u16,
    pub endpoint_binding: ExportEndpointBinding,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportExportBundle {
    pub format_kind: String,
    pub schema_version: String,
    pub config_schema_version: String,
    pub tunnels: Vec<ExportTunnelRecord>,
    #[serde(default)]
    pub extensions: HashMap<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ForwardCompatibilityNote {
    NewerSchemaMinorVersion { imported: String, supported: String },
    NewerConfigSchemaVersion { imported: String, supported: String },
    IgnoredExtensionField { field: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportExportResult {
    pub config: GripConfig,
    pub notes: Vec<ForwardCompatibilityNote>,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ImportExportFormatError {
    #[error("import/export format kind must be `{expected}` (got `{actual}`)")]
    InvalidFormatKind {
        expected: &'static str,
        actual: String,
    },
    #[error("schema version tag `{tag}` must use `v<major>.<minor>` format")]
    InvalidSchemaVersionTag { tag: String },
    #[error("unsupported schema major version `{imported}` (supported `{supported}`)")]
    UnsupportedSchemaMajorVersion { imported: u16, supported: u16 },
    #[error("tunnel name must be non-empty")]
    InvalidTunnelName,
    #[error("tunnel `{tunnel_name}` has invalid destination port (must be > 0)")]
    InvalidDestinationPort { tunnel_name: String },
    #[error("tunnel `{tunnel_name}` has invalid endpoint binding")]
    InvalidEndpointBinding { tunnel_name: String },
    #[error("tunnel `{tunnel_name}` has invalid custom domain `{custom_domain}`")]
    InvalidCustomDomain {
        tunnel_name: String,
        custom_domain: String,
    },
    #[error("failed to serialize import/export bundle: {0}")]
    Serialization(String),
    #[error("failed to deserialize import/export bundle: {0}")]
    Deserialization(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImportExportFormat;

impl ImportExportFormat {
    pub fn export_bundle(config: &GripConfig) -> ImportExportBundle {
        let tunnels = config
            .tunnels
            .iter()
            .map(|tunnel| ExportTunnelRecord {
                name: tunnel.name.clone(),
                protocol: match tunnel.protocol {
                    TunnelProtocol::Http => ExportTunnelProtocol::Http,
                    TunnelProtocol::Tcp => ExportTunnelProtocol::Tcp,
                },
                destination_port: tunnel.destination_port,
                endpoint_binding: match &tunnel.endpoint_binding {
                    EndpointBinding::SharedWildcard => ExportEndpointBinding {
                        kind: ExportEndpointBindingKind::SharedWildcard,
                        custom_domain: None,
                    },
                    EndpointBinding::CustomDomain(domain) => ExportEndpointBinding {
                        kind: ExportEndpointBindingKind::CustomDomain,
                        custom_domain: Some(domain.clone()),
                    },
                },
            })
            .collect::<Vec<_>>();

        ImportExportBundle {
            format_kind: IMPORT_EXPORT_FORMAT_KIND.to_string(),
            schema_version: CURRENT_SCHEMA_VERSION_TAG.to_string(),
            config_schema_version: config.schema_version.clone(),
            tunnels,
            extensions: HashMap::new(),
        }
    }

    pub fn export_to_json(config: &GripConfig) -> Result<String, ImportExportFormatError> {
        let bundle = Self::export_bundle(config);
        serde_json::to_string_pretty(&bundle)
            .map_err(|error| ImportExportFormatError::Serialization(error.to_string()))
    }

    pub fn import_bundle(
        bundle: ImportExportBundle,
    ) -> Result<ImportExportResult, ImportExportFormatError> {
        if bundle.format_kind != IMPORT_EXPORT_FORMAT_KIND {
            return Err(ImportExportFormatError::InvalidFormatKind {
                expected: IMPORT_EXPORT_FORMAT_KIND,
                actual: bundle.format_kind,
            });
        }

        let imported_schema = ImportExportSchemaVersion::parse(&bundle.schema_version)?;
        if imported_schema.major != CURRENT_SCHEMA_MAJOR {
            return Err(ImportExportFormatError::UnsupportedSchemaMajorVersion {
                imported: imported_schema.major,
                supported: CURRENT_SCHEMA_MAJOR,
            });
        }

        let mut notes = Vec::new();
        if imported_schema.minor > CURRENT_SCHEMA_MINOR {
            notes.push(ForwardCompatibilityNote::NewerSchemaMinorVersion {
                imported: imported_schema.to_tag(),
                supported: CURRENT_SCHEMA_VERSION_TAG.to_string(),
            });
        }

        let supported_config_major = parse_config_schema_major(MIGRATION_CONFIG_SCHEMA_VERSION)?;
        let imported_config_major = parse_config_schema_major(&bundle.config_schema_version)?;
        if imported_config_major > supported_config_major {
            notes.push(ForwardCompatibilityNote::NewerConfigSchemaVersion {
                imported: bundle.config_schema_version.clone(),
                supported: MIGRATION_CONFIG_SCHEMA_VERSION.to_string(),
            });
        }

        let mut extension_fields = bundle.extensions.keys().cloned().collect::<Vec<_>>();
        extension_fields.sort();
        for field in extension_fields {
            notes.push(ForwardCompatibilityNote::IgnoredExtensionField { field });
        }

        let mut tunnels = Vec::with_capacity(bundle.tunnels.len());
        for record in bundle.tunnels {
            let tunnel_name = validate_tunnel_name(&record.name)?.to_string();
            if record.destination_port == 0 {
                return Err(ImportExportFormatError::InvalidDestinationPort { tunnel_name });
            }

            let protocol = match record.protocol {
                ExportTunnelProtocol::Http => TunnelProtocol::Http,
                ExportTunnelProtocol::Tcp => TunnelProtocol::Tcp,
            };

            let endpoint_binding = match record.endpoint_binding.kind {
                ExportEndpointBindingKind::SharedWildcard => {
                    if record.endpoint_binding.custom_domain.is_some() {
                        return Err(ImportExportFormatError::InvalidEndpointBinding {
                            tunnel_name,
                        });
                    }
                    EndpointBinding::SharedWildcard
                }
                ExportEndpointBindingKind::CustomDomain => {
                    let domain = record.endpoint_binding.custom_domain.ok_or(
                        ImportExportFormatError::InvalidEndpointBinding {
                            tunnel_name: tunnel_name.clone(),
                        },
                    )?;
                    let domain = validate_custom_domain(&tunnel_name, &domain)?;
                    EndpointBinding::CustomDomain(domain)
                }
            };

            tunnels.push(GripTunnelConfig {
                name: tunnel_name,
                protocol,
                destination_port: record.destination_port,
                endpoint_binding,
            });
        }

        Ok(ImportExportResult {
            config: GripConfig {
                schema_version: bundle.config_schema_version,
                tunnels,
            },
            notes,
        })
    }

    pub fn import_from_json(json: &str) -> Result<ImportExportResult, ImportExportFormatError> {
        let bundle = serde_json::from_str::<ImportExportBundle>(json)
            .map_err(|error| ImportExportFormatError::Deserialization(error.to_string()))?;
        Self::import_bundle(bundle)
    }
}

fn parse_config_schema_major(tag: &str) -> Result<u16, ImportExportFormatError> {
    let Some(without_prefix) = tag.trim().strip_prefix('v') else {
        return Err(ImportExportFormatError::InvalidSchemaVersionTag {
            tag: tag.to_string(),
        });
    };
    without_prefix
        .parse::<u16>()
        .map_err(|_| ImportExportFormatError::InvalidSchemaVersionTag {
            tag: tag.to_string(),
        })
}

fn validate_tunnel_name(name: &str) -> Result<&str, ImportExportFormatError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(ImportExportFormatError::InvalidTunnelName);
    }
    Ok(trimmed)
}

fn validate_custom_domain(
    tunnel_name: &str,
    custom_domain: &str,
) -> Result<String, ImportExportFormatError> {
    let normalized = custom_domain.trim();
    if normalized.is_empty() || normalized.contains(char::is_whitespace) {
        return Err(ImportExportFormatError::InvalidCustomDomain {
            tunnel_name: tunnel_name.to_string(),
            custom_domain: custom_domain.to_string(),
        });
    }
    Ok(normalized.to_string())
}

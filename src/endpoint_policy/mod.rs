use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExistingEndpoint<'a> {
    pub canonical_name: &'a str,
    pub owner_id: &'a str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EndpointPolicyError {
    InvalidName,
    NameConflict {
        canonical_name: String,
        existing_owner_id: String,
        ownership_mismatch: bool,
    },
}

pub fn enforce_create_policy<'a>(
    requested_name: &str,
    requester_owner_id: &str,
    existing_endpoints: impl IntoIterator<Item = ExistingEndpoint<'a>>,
) -> Result<String, EndpointPolicyError> {
    let canonical_name = canonicalize_name(requested_name)?;

    if let Some(existing) = existing_endpoints
        .into_iter()
        .find(|endpoint| endpoint.canonical_name == canonical_name)
    {
        return Err(EndpointPolicyError::NameConflict {
            canonical_name,
            existing_owner_id: existing.owner_id.to_string(),
            ownership_mismatch: existing.owner_id != requester_owner_id,
        });
    }

    Ok(canonical_name)
}

pub fn canonicalize_name(requested_name: &str) -> Result<String, EndpointPolicyError> {
    let canonical_name = requested_name.trim().to_ascii_lowercase();
    if canonical_name.is_empty() {
        return Err(EndpointPolicyError::InvalidName);
    }

    let valid = canonical_name
        .chars()
        .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-');
    if !valid {
        return Err(EndpointPolicyError::InvalidName);
    }

    Ok(canonical_name)
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EndpointAuditAction {
    Create,
    Delete,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct EndpointAuditEvent {
    pub action: EndpointAuditAction,
    pub actor_owner_id: String,
    pub resource_owner_id: String,
    pub endpoint_name: String,
    pub reason: &'static str,
}

impl EndpointAuditEvent {
    pub fn ownership_mismatch(
        action: EndpointAuditAction,
        actor_owner_id: impl Into<String>,
        resource_owner_id: impl Into<String>,
        endpoint_name: impl Into<String>,
    ) -> Self {
        Self {
            action,
            actor_owner_id: actor_owner_id.into(),
            resource_owner_id: resource_owner_id.into(),
            endpoint_name: endpoint_name.into(),
            reason: "ownership_mismatch",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{canonicalize_name, enforce_create_policy, EndpointPolicyError, ExistingEndpoint};

    #[test]
    fn canonicalize_converts_to_lowercase() {
        let canonical = canonicalize_name(" My-App ").expect("name should canonicalize");
        assert_eq!(canonical, "my-app");
    }

    #[test]
    fn canonicalize_rejects_invalid_chars() {
        let result = canonicalize_name("my app");
        assert!(matches!(result, Err(EndpointPolicyError::InvalidName)));
    }

    #[test]
    fn create_policy_detects_conflict() {
        let result = enforce_create_policy(
            "my-app",
            "alice",
            [ExistingEndpoint {
                canonical_name: "my-app",
                owner_id: "bob",
            }],
        );

        match result {
            Err(EndpointPolicyError::NameConflict {
                canonical_name,
                existing_owner_id,
                ownership_mismatch,
            }) => {
                assert_eq!(canonical_name, "my-app");
                assert_eq!(existing_owner_id, "bob");
                assert!(ownership_mismatch);
            }
            other => panic!("expected name conflict, got {other:?}"),
        }
    }
}

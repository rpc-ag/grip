use std::fs;

const DIAGNOSTIC_AND_SIGNAL_CODES: &[&str] = &[
    "grip::cli::unknown_profile",
    "grip::cli::profile_config_not_found",
    "grip::cli::profile_config_read_failed",
    "grip::cli::profile_config_parse_failed",
    "grip::cli::login_token_empty",
    "grip::cli::http_path_invalid",
    "grip::control_api::token_missing",
    "grip::control_api::token_invalid",
    "grip::control_api::token_revoked",
    "grip::control_api::token_expired",
    "grip::control_api::invalid_request",
    "grip::control_api::endpoint_name_invalid",
    "grip::control_api::endpoint_name_conflict",
    "grip::control_api::tunnel_not_found",
    "grip::control_api::owner_mismatch",
    "grip::control_api::state_unavailable",
    "grip::control_api::idempotency_key_missing",
    "grip::control_api::idempotency_key_invalid",
    "grip::control_api::idempotency_payload_conflict",
    "grip::domain::invalid_id",
    "grip::domain::illegal_transition",
    "grip::runtime::operator_failure",
    "grip::runtime::shutdown_timeout",
    "grip::runtime::conn_supervisor_overflow",
    "grip::runtime::stream_registry_overflow",
    "grip::runtime::persistence_worker_overflow",
    "grip::runtime::introspection_worker_overflow",
    "grip::runtime::pool_io_overloaded",
    "grip::runtime::pool_blocking_overloaded",
    "grip::runtime::pool_introspection_overloaded",
    "grip::runtime::pool_plugin_policy_overloaded",
    "grip::transport::io_failure",
];

const CONTROL_API_ENVELOPE_CODES: &[&str] = &[
    "CONTROL_TOKEN_MISSING",
    "CONTROL_TOKEN_INVALID",
    "CONTROL_TOKEN_REVOKED",
    "CONTROL_TOKEN_EXPIRED",
    "CONTROL_INVALID_REQUEST",
    "CONTROL_ENDPOINT_NAME_INVALID",
    "CONTROL_ENDPOINT_NAME_CONFLICT",
    "CONTROL_TUNNEL_NOT_FOUND",
    "CONTROL_OWNER_MISMATCH",
    "CONTROL_STATE_UNAVAILABLE",
    "CONTROL_IDEMPOTENCY_KEY_MISSING",
    "CONTROL_IDEMPOTENCY_KEY_INVALID",
    "CONTROL_IDEMPOTENCY_PAYLOAD_CONFLICT",
];

fn assert_row_has_trigger_and_remediation(doc: &str, code: &str) {
    let needle = format!("| `{code}` |");
    let line = doc
        .lines()
        .find(|line| line.contains(&needle))
        .unwrap_or_else(|| panic!("taxonomy doc must contain table row for `{code}`"));
    let columns: Vec<_> = line.split('|').map(str::trim).collect();

    assert!(
        columns.len() >= 5,
        "taxonomy row for `{code}` must include at least code/trigger/remediation columns: {line}"
    );

    let trigger = columns[2];
    let remediation = columns[3];
    assert!(
        !trigger.is_empty() && trigger != "-",
        "taxonomy row for `{code}` must define trigger condition: {line}"
    );
    assert!(
        !remediation.is_empty() && remediation != "-",
        "taxonomy row for `{code}` must define remediation hint: {line}"
    );
}

#[test]
fn mvp_error_taxonomy_doc_maps_public_codes_to_trigger_and_remediation() {
    let doc = fs::read_to_string("docs/mvp-error-taxonomy.md")
        .expect("mvp error taxonomy doc should exist");

    assert!(doc.contains("# MVP Error Taxonomy (`miette::Diagnostic`)"));
    assert!(doc.contains("## Diagnostic and signal code mapping"));
    assert!(doc.contains("## Control API envelope code mapping"));

    for code in DIAGNOSTIC_AND_SIGNAL_CODES {
        assert_row_has_trigger_and_remediation(&doc, code);
    }
    for code in CONTROL_API_ENVELOPE_CODES {
        assert_row_has_trigger_and_remediation(&doc, code);
    }
}

use grip::domain::hook_lifecycle::CURRENT_HOOK_LIFECYCLE_SCHEMA_VERSION;
use grip::domain::plugin_sdk_contract::{
    render_plugin_sdk_compatibility_summary_markdown, PluginSdkContractError,
    PluginSdkContractFormat, SemverCompatibilityPolicy,
};
use std::env;
use std::fs;
use std::path::PathBuf;

#[test]
fn phase04_plugin_sdk_contract_exports_versioned_contract_and_compatibility_report() {
    let contract = PluginSdkContractFormat::default_contract();
    PluginSdkContractFormat::verify_contract(&contract).expect("default contract should verify");

    assert_eq!(
        contract.format_kind,
        "grip.extensibility.plugin_sdk_contract"
    );
    assert_eq!(contract.schema_version, "v1.0");
    assert_eq!(contract.sdk_name, "grip-plugin-sdk");
    assert_eq!(
        contract.semver_policy,
        SemverCompatibilityPolicy::MajorEqualRuntimeGteMinimum
    );
    assert_eq!(contract.hook_lifecycle_schema_version, "v1.0");

    let report = PluginSdkContractFormat::evaluate_runtime_compatibility(
        &contract,
        "1.2.3",
        CURRENT_HOOK_LIFECYCLE_SCHEMA_VERSION,
    )
    .expect("compatibility report");
    assert!(report.compatible);
    assert!(report.reasons.is_empty());

    let json = PluginSdkContractFormat::export_to_json(&contract).expect("export contract json");
    let imported = PluginSdkContractFormat::import_from_json(&json).expect("import contract json");
    assert_eq!(imported, contract);

    let contract_path = env_path(
        "PHASE04_PLUGIN_SDK_CONTRACT_PATH",
        "ci-artifacts/phase04-plugin-sdk/phase04-plugin-sdk-contract.json",
    );
    let summary_path = env_path(
        "PHASE04_PLUGIN_SDK_SUMMARY_PATH",
        "ci-artifacts/phase04-plugin-sdk/phase04-plugin-sdk-summary.md",
    );
    if let Some(parent) = contract_path.parent() {
        fs::create_dir_all(parent).expect("create plugin sdk artifact directory");
    }

    fs::write(&contract_path, &json).expect("write contract json");
    fs::write(
        &summary_path,
        render_plugin_sdk_compatibility_summary_markdown(&contract, &report),
    )
    .expect("write compatibility summary");

    let json_contents = fs::read_to_string(&contract_path).expect("read contract json");
    assert!(json_contents.contains("\"format_kind\": \"grip.extensibility.plugin_sdk_contract\""));
    assert!(json_contents.contains("\"schema_version\": \"v1.0\""));
    assert!(json_contents.contains("\"semver_policy\": \"major_equal_runtime_gte_minimum\""));
    assert!(json_contents.contains("\"sdk_version\": \"1.0.0\""));
}

#[test]
fn plugin_sdk_contract_compatibility_rejects_major_version_mismatch() {
    let contract = PluginSdkContractFormat::default_contract();
    let report = PluginSdkContractFormat::evaluate_runtime_compatibility(
        &contract,
        "2.0.0",
        CURRENT_HOOK_LIFECYCLE_SCHEMA_VERSION,
    )
    .expect("compatibility report");

    assert!(!report.compatible);
    assert!(report
        .reasons
        .iter()
        .any(|reason| reason.contains("major version mismatch")));
}

#[test]
fn plugin_sdk_contract_compatibility_rejects_runtime_below_minimum_or_schema_mismatch() {
    let contract = PluginSdkContractFormat::default_contract();
    let report =
        PluginSdkContractFormat::evaluate_runtime_compatibility(&contract, "1.0.0", "v2.0")
            .expect("compatibility report");

    assert!(!report.compatible);
    assert!(report
        .reasons
        .iter()
        .any(|reason| reason.contains("hook lifecycle schema mismatch")));

    let report = PluginSdkContractFormat::evaluate_runtime_compatibility(
        &contract,
        "0.9.9",
        CURRENT_HOOK_LIFECYCLE_SCHEMA_VERSION,
    )
    .expect("compatibility report");
    assert!(!report.compatible);
    assert!(report
        .reasons
        .iter()
        .any(|reason| reason.contains("lower than minimum required")));
}

#[test]
fn plugin_sdk_contract_rejects_missing_required_hook() {
    let mut contract = PluginSdkContractFormat::default_contract();
    contract
        .hooks
        .retain(|hook| hook.as_str() != "endpoint_lifecycle");

    let result = PluginSdkContractFormat::verify_contract(&contract);
    assert!(matches!(
        result,
        Err(PluginSdkContractError::MissingRequiredHooks(ref missing))
            if missing.contains("endpoint_lifecycle")
    ));
}

fn env_path(name: &str, default: &str) -> PathBuf {
    env::var(name)
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(default))
}

use grip::domain::extension_process_boundary::{
    render_extension_process_boundary_summary_markdown, ExtensionExecutionDecision,
    ExtensionInvocationObservation, ExtensionProcessBoundaryError, ExtensionProcessBoundaryFormat,
};
use grip::domain::hook_lifecycle::HookName;
use std::env;
use std::fs;
use std::path::PathBuf;

#[test]
fn phase04_extension_process_boundary_contract_exports_and_enforces_quota_decisions() {
    let contract = ExtensionProcessBoundaryFormat::default_contract();
    ExtensionProcessBoundaryFormat::verify_contract(&contract).expect("default contract");

    assert_eq!(
        contract.format_kind,
        "grip.extensibility.process_boundary_contract"
    );
    assert_eq!(contract.schema_version, "v1.0");
    assert_eq!(contract.quotas.cpu_limit_percent, 20);
    assert_eq!(contract.quotas.memory_limit_mib, 128);
    assert_eq!(contract.quotas.policy_eval_timeout_budget_ms, 250);
    assert_eq!(contract.quotas.hook_timeout_budget_ms, 1000);

    let allow = ExtensionProcessBoundaryFormat::evaluate_observation(
        &contract,
        ExtensionInvocationObservation {
            hook: HookName::PostAuth,
            cpu_percent: 9,
            memory_mib: 42,
            elapsed_ms: 120,
            network_egress_attempted: false,
            process_boundary_healthy: true,
        },
    )
    .expect("allow evaluation");
    assert_eq!(allow.decision, ExtensionExecutionDecision::Allow);
    assert!(allow.reasons.is_empty());

    let kill = ExtensionProcessBoundaryFormat::evaluate_observation(
        &contract,
        ExtensionInvocationObservation {
            hook: HookName::PolicyEval,
            cpu_percent: 12,
            memory_mib: 40,
            elapsed_ms: 280,
            network_egress_attempted: true,
            process_boundary_healthy: true,
        },
    )
    .expect("kill evaluation");
    assert_eq!(kill.decision, ExtensionExecutionDecision::KillWorker);
    assert!(kill
        .reasons
        .iter()
        .any(|reason| reason.contains("network egress attempted")));
    assert!(kill
        .reasons
        .iter()
        .any(|reason| reason.contains("timeout budget")));

    let json = ExtensionProcessBoundaryFormat::export_to_json(&contract).expect("export json");
    let imported = ExtensionProcessBoundaryFormat::import_from_json(&json).expect("import json");
    assert_eq!(imported, contract);

    let contract_path = env_path(
        "PHASE04_EXTENSION_PROCESS_CONTRACT_PATH",
        "ci-artifacts/phase04-extension-process/phase04-extension-process-contract.json",
    );
    let summary_path = env_path(
        "PHASE04_EXTENSION_PROCESS_SUMMARY_PATH",
        "ci-artifacts/phase04-extension-process/phase04-extension-process-summary.md",
    );
    if let Some(parent) = contract_path.parent() {
        fs::create_dir_all(parent).expect("create extension process artifact directory");
    }

    fs::write(&contract_path, &json).expect("write extension process contract");
    fs::write(
        &summary_path,
        render_extension_process_boundary_summary_markdown(&contract),
    )
    .expect("write extension process summary");

    let json_contents = fs::read_to_string(&contract_path).expect("read extension process json");
    assert!(
        json_contents.contains("\"format_kind\": \"grip.extensibility.process_boundary_contract\"")
    );
    assert!(json_contents.contains("\"schema_version\": \"v1.0\""));
    assert!(json_contents.contains("\"ipc_transport\": \"unix_domain_socket\""));
    assert!(json_contents.contains("\"invoke_hook\""));
    assert!(json_contents.contains("\"audit_event\""));
}

#[test]
fn extension_process_boundary_rejects_invalid_quota_policy() {
    let mut contract = ExtensionProcessBoundaryFormat::default_contract();
    contract.quotas.cpu_limit_percent = 0;

    let result = ExtensionProcessBoundaryFormat::verify_contract(&contract);
    assert!(matches!(
        result,
        Err(ExtensionProcessBoundaryError::InvalidCpuLimitPercent { observed: 0 })
    ));
}

#[test]
fn extension_process_boundary_denies_when_cpu_or_memory_exceeds_caps() {
    let contract = ExtensionProcessBoundaryFormat::default_contract();
    let report = ExtensionProcessBoundaryFormat::evaluate_observation(
        &contract,
        ExtensionInvocationObservation {
            hook: HookName::EndpointLifecycle,
            cpu_percent: 55,
            memory_mib: 512,
            elapsed_ms: 180,
            network_egress_attempted: false,
            process_boundary_healthy: true,
        },
    )
    .expect("deny evaluation");

    assert_eq!(report.decision, ExtensionExecutionDecision::Deny);
    assert!(report.reasons.iter().any(|reason| reason.contains("cpu")));
    assert!(report
        .reasons
        .iter()
        .any(|reason| reason.contains("memory")));
}

fn env_path(name: &str, default: &str) -> PathBuf {
    env::var(name)
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(default))
}

use grip::domain::hook_lifecycle::{
    render_hook_lifecycle_summary_markdown, HookFailureMode, HookLifecycleError,
    HookLifecycleSpecFormat, HookName, DEFAULT_HOOK_TIMEOUT_BUDGET_MS,
    POLICY_EVAL_TIMEOUT_BUDGET_MS,
};
use std::env;
use std::fs;
use std::path::PathBuf;

#[test]
fn phase04_hook_lifecycle_defines_versioned_contract_and_writes_artifacts() {
    let spec = HookLifecycleSpecFormat::default_spec();
    HookLifecycleSpecFormat::verify_spec(&spec).expect("default hook lifecycle spec should verify");

    assert_eq!(spec.format_kind, "grip.extensibility.hook_lifecycle");
    assert_eq!(spec.schema_version, "v1.0");
    assert_eq!(spec.entries.len(), 4);

    let pre_auth = spec
        .entries
        .iter()
        .find(|entry| entry.hook == HookName::PreAuth)
        .expect("pre_auth entry");
    assert_eq!(pre_auth.timeout_budget_ms, DEFAULT_HOOK_TIMEOUT_BUDGET_MS);
    assert_eq!(pre_auth.failure_mode, HookFailureMode::DenyOnError);

    let policy_eval = spec
        .entries
        .iter()
        .find(|entry| entry.hook == HookName::PolicyEval)
        .expect("policy_eval entry");
    assert_eq!(policy_eval.timeout_budget_ms, POLICY_EVAL_TIMEOUT_BUDGET_MS);
    assert_eq!(policy_eval.failure_mode, HookFailureMode::DenyOnError);

    let json = HookLifecycleSpecFormat::export_to_json(&spec).expect("export lifecycle json");
    let imported = HookLifecycleSpecFormat::import_from_json(&json).expect("import lifecycle json");
    assert_eq!(imported, spec);

    let json_path = env_path(
        "PHASE04_HOOK_LIFECYCLE_SPEC_PATH",
        "ci-artifacts/phase04-hook-lifecycle/phase04-hook-lifecycle-spec.json",
    );
    let summary_path = env_path(
        "PHASE04_HOOK_LIFECYCLE_SUMMARY_PATH",
        "ci-artifacts/phase04-hook-lifecycle/phase04-hook-lifecycle-summary.md",
    );
    if let Some(parent) = json_path.parent() {
        fs::create_dir_all(parent).expect("create hook lifecycle artifact directory");
    }

    fs::write(&json_path, &json).expect("write hook lifecycle spec");
    fs::write(&summary_path, render_hook_lifecycle_summary_markdown(&spec))
        .expect("write hook lifecycle summary");

    let json_contents = fs::read_to_string(&json_path).expect("read hook lifecycle spec");
    assert!(json_contents.contains("\"format_kind\": \"grip.extensibility.hook_lifecycle\""));
    assert!(json_contents.contains("\"schema_version\": \"v1.0\""));
    assert!(json_contents.contains("\"hook\": \"pre_auth\""));
    assert!(json_contents.contains("\"hook\": \"post_auth\""));
    assert!(json_contents.contains("\"hook\": \"policy_eval\""));
    assert!(json_contents.contains("\"hook\": \"endpoint_lifecycle\""));
}

#[test]
fn hook_lifecycle_rejects_missing_required_hook() {
    let mut spec = HookLifecycleSpecFormat::default_spec();
    spec.entries
        .retain(|entry| entry.hook != HookName::EndpointLifecycle);

    let result = HookLifecycleSpecFormat::verify_spec(&spec);
    assert!(matches!(
        result,
        Err(HookLifecycleError::MissingHookEntries(ref missing)) if missing.contains("endpoint_lifecycle")
    ));
}

#[test]
fn hook_lifecycle_rejects_duplicate_hook_entry() {
    let mut spec = HookLifecycleSpecFormat::default_spec();
    let duplicate = spec
        .entries
        .iter()
        .find(|entry| entry.hook == HookName::PreAuth)
        .expect("pre_auth")
        .clone();
    spec.entries.push(duplicate);

    let result = HookLifecycleSpecFormat::verify_spec(&spec);
    assert!(matches!(
        result,
        Err(HookLifecycleError::DuplicateHookEntry(HookName::PreAuth))
    ));
}

fn env_path(name: &str, default: &str) -> PathBuf {
    env::var(name)
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(default))
}

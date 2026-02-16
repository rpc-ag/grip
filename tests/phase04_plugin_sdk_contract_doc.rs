use std::fs;

#[test]
fn phase04_plugin_sdk_contract_doc_covers_semver_policy_and_compatibility_tests() {
    let doc = fs::read_to_string("docs/phase04-plugin-sdk-contract.md")
        .expect("phase04 plugin sdk contract doc should exist");

    assert!(doc.contains("# Phase 04 Plugin SDK Contracts"));
    assert!(doc.contains("grip.extensibility.plugin_sdk_contract"));
    assert!(doc.contains("v1.0"));
    assert!(doc.contains("major_equal_runtime_gte_minimum"));
    assert!(doc.contains("pre_auth"));
    assert!(doc.contains("post_auth"));
    assert!(doc.contains("policy_eval"));
    assert!(doc.contains("endpoint_lifecycle"));
    assert!(doc.contains("src/domain/plugin_sdk_contract.rs"));
    assert!(doc.contains("scripts/phase04-plugin-sdk-contract-check.sh"));
    assert!(doc.contains("phase04-plugin-sdk-contract.json"));
    assert!(doc.contains("phase04-plugin-sdk-summary.md"));
    assert!(doc.contains(
        "cargo test --test phase04_plugin_sdk_contract --test phase04_plugin_sdk_contract_runner --test phase04_plugin_sdk_contract_doc -- --test-threads=1"
    ));
    assert!(doc.contains("bash scripts/phase04-plugin-sdk-contract-check.sh"));
}

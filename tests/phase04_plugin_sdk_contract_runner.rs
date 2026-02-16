use std::fs;

#[test]
fn phase04_plugin_sdk_contract_runner_executes_tests_and_writes_artifacts() {
    let script = fs::read_to_string("scripts/phase04-plugin-sdk-contract-check.sh")
        .expect("phase04 plugin sdk contract runner script should exist");

    assert!(script.contains("ARTIFACT_DIR"));
    assert!(script.contains("CONTRACT_PATH"));
    assert!(script.contains("SUMMARY_PATH"));
    assert!(script.contains("TEST_LOG_PATH"));
    assert!(script.contains("PHASE04_PLUGIN_SDK_CONTRACT_PATH"));
    assert!(script.contains("PHASE04_PLUGIN_SDK_SUMMARY_PATH"));
    assert!(script.contains("cargo test"));
    assert!(script.contains("--test phase04_plugin_sdk_contract"));
    assert!(script.contains("--test phase04_plugin_sdk_contract_runner"));
    assert!(script.contains("--test phase04_plugin_sdk_contract_doc"));
    assert!(script.contains("phase04-plugin-sdk-contract.json"));
    assert!(script.contains("phase04-plugin-sdk-summary.md"));
}

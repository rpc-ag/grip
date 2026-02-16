# Phase 04 Plugin SDK Contracts

Phase 04 ships versioned plugin SDK contracts with explicit semver compatibility rules.

## Contract identity

- format kind: `grip.extensibility.plugin_sdk_contract`
- schema version: `v1.0`

## Semver policy

- policy name: `major_equal_runtime_gte_minimum`
- compatibility requires:
  - runtime SDK major version equals contract SDK major version
  - runtime SDK version is greater than or equal to contract minimum runtime version
  - runtime hook lifecycle schema version equals the contract hook lifecycle schema version

## Required hook coverage

Contracts must include each hook exactly once:

- `pre_auth`
- `post_auth`
- `policy_eval`
- `endpoint_lifecycle`

## Implementation

- `src/domain/plugin_sdk_contract.rs`
  - `PluginSdkContractFormat::default_contract`
  - `PluginSdkContractFormat::verify_contract`
  - `PluginSdkContractFormat::evaluate_runtime_compatibility`
  - `PluginSdkContractFormat::export_to_json`
  - `PluginSdkContractFormat::import_from_json`

## Verification artifacts

- `scripts/phase04-plugin-sdk-contract-check.sh`
- generated artifacts:
  - `ci-artifacts/phase04-plugin-sdk/phase04-plugin-sdk-contract.json`
  - `ci-artifacts/phase04-plugin-sdk/phase04-plugin-sdk-summary.md`
  - `ci-artifacts/phase04-plugin-sdk/phase04-plugin-sdk-tests.log`

## Verification

```bash
cargo test --test phase04_plugin_sdk_contract --test phase04_plugin_sdk_contract_runner --test phase04_plugin_sdk_contract_doc -- --test-threads=1
bash scripts/phase04-plugin-sdk-contract-check.sh
```

# Phase 04 Plugin SDK Contract Summary

- format kind: `grip.extensibility.plugin_sdk_contract`
- schema version: `v1.0`
- sdk name: `grip-plugin-sdk`
- sdk version: `1.0.0`
- semver policy: `major_equal_runtime_gte_minimum`
- minimum runtime version: `1.0.0`
- hook lifecycle schema version: `v1.0`

## Hooks

- `endpoint_lifecycle`
- `policy_eval`
- `post_auth`
- `pre_auth`

## Capabilities

- `auth_hooks`
- `endpoint_lifecycle_hooks`
- `policy_evaluation`

## Compatibility Evaluation

- runtime sdk version: `1.2.3`
- runtime hook lifecycle schema version: `v1.0`
- compatible: `true`
- reasons: none

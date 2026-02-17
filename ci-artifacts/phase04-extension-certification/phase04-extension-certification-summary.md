# Phase 04 Extension Certification Summary

- extension: `policy-gateway`
- extension version: `1.2.3`
- process boundary schema version: `v1.0`
- certified: `true`

| check_id | area | passed | expected | observed |
| --- | --- | --- | --- | --- |
| `security.signed_package` | `security` | `true` | signed package verification is required | signed_package=true policy_required=true |
| `security.capability_grants` | `security` | `true` | explicit capability grants are required | capability_grants_declared=true policy_required=true |
| `security.deny_network_egress` | `security` | `true` | network egress must be deny-by-default | deny_network_egress_enabled=true policy_required=true |
| `security.audit_invocations` | `security` | `true` | every invocation must emit audit events | audit_log_emitted=true policy_required=true |
| `latency.policy_eval_p99` | `latency` | `true` | policy_eval p99 must be <= 250ms | policy_eval p99 observed 150ms |
| `latency.hook_p99` | `latency` | `true` | hook p99 must be <= 1000ms | hook p99 observed 400ms |
| `resource.cpu_peak` | `resource_profile` | `true` | cpu peak must be <= 20% | cpu peak observed 15% |
| `resource.memory_peak` | `resource_profile` | `true` | memory peak must be <= 128MiB | memory peak observed 64MiB |
| `resource.kill_on_timeout` | `resource_profile` | `true` | timeout breach must trigger worker kill | timeout_kill_enforced=true policy_required=true |

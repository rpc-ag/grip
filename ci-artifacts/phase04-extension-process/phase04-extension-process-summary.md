# Phase 04 Extension Process-Boundary Contract Summary

- format kind: `grip.extensibility.process_boundary_contract`
- schema version: `v1.0`
- ipc transport: `unix_domain_socket`
- cpu limit: `20`%
- memory limit: `128 MiB`
- policy_eval timeout budget: `250ms`
- other-hook timeout budget: `1000ms`

## Required IPC Message Kinds

- `audit_event`
- `heartbeat`
- `hook_result`
- `invoke_hook`
- `shutdown`

## Sandbox Policy

- out_of_process_required: `true`
- deny_network_egress: `true`
- kill_on_timeout: `true`
- require_signed_packages: `true`
- require_capability_grants: `true`
- audit_each_invocation: `true`

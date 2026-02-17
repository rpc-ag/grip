# Phase 01 Runtime Diagnostics + Instrumentation Core Closure

This closure completes the final Phase 01 engineering runtime batch:

- `97` operator-facing diagnostic metadata on domain/runtime errors (`miette` codes + remediation help)
- `98` spawn wrapper enforcement for runtime task instrumentation fields (`task_name`, `parent_id`)

## Implementation contract

- Domain/runtime operator-visible failures expose stable diagnostic codes and remediation help text.
- Runtime task creation uses the shared spawn wrapper and emits `runtime_task` spans with required `task_name` and `parent_id` fields.
- Direct `tokio::spawn` usage is rejected for phase-owned runtime modules.

## Verification suite

- `error_taxonomy`
- `error_taxonomy_doc`
- `operator_error_snapshot`
- `runtime_diagnostics_metadata`
- `spawn_instrumentation`
- `spawn_instrumentation_doc`
- `phase01_runtime_diagnostics_instrumentation_core_doc`
- `phase01_runtime_diagnostics_instrumentation_core_runner`

## Runner

- `scripts/phase01-runtime-diagnostics-instrumentation-core-check.sh`

```bash
bash scripts/phase01-runtime-diagnostics-instrumentation-core-check.sh
```

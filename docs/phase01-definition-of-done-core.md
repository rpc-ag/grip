# Phase 01 Definition of Done Core Closure

This closure verifies and closes the remaining Phase 01 Definition-of-Done checklist:

- no `.unwrap()`/`.expect()` in production runtime/domain paths
- explicit actor queue capacities + deterministic overflow behavior
- one shared `Actor` trait across control-plane workers
- explicit mailbox mode transitions
- shutdown cancellation + deadline-enforced drain behavior
- shutdown integration tests for normal and forced-timeout paths
- CI-style `rustfmt` + `clippy -D warnings` enforcement
- runtime spawn instrumentation (`task_name`, `parent_id`) enforcement
- resource-budget config rejection for invalid combinations
- sustained `>90%` mailbox saturation warning/degrade guardrail behavior

## Implementation contract

- Production targets (`--lib --bins`) fail CI-style lint gates if `unwrap`/`expect` appears.
- Runtime policies remain deterministic and typed for overflow, shutdown, and saturation transitions.
- Spawn instrumentation contract is enforced via runtime span validation and direct `tokio::spawn` prohibition in phase-owned runtime modules.

## Verification suite

- `runtime::actor_graph::tests::core_workers_compile_against_actor_trait` (lib)
- `actor_skeleton_graph`
- `actor_overflow`
- `mailbox_mode_transitions`
- `shutdown_coordinator`
- `spawn_instrumentation`
- `config_budget_validation`
- `saturation_guardrail`
- `rust_house_gates_ci`
- `phase01_definition_of_done_core_doc`
- `phase01_definition_of_done_core_runner`

## Runner

- `scripts/phase01-definition-of-done-core-check.sh`

```bash
bash scripts/phase01-definition-of-done-core-check.sh
```

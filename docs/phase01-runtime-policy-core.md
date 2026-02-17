# Phase 01 Runtime Policy Core Closure

This closure completes the Phase 01 engineering policy batch:

- `90` global resource budget contract with central derivation model
- `91` actor supervision strategy wiring (`Fatal`/`RestartWithBackoff`/`Escalate`) per worker
- `92` explicit actor mailbox mode transitions (`Running -> Draining -> RejectingNew -> Stopped`) with deterministic rejection behavior
- `93` overload tiering runtime scaffold for class-based behavior routing

## Implementation contract

- Resource-budget configuration derives bounded actor mailbox capacities from global session/stream/memory/fd constraints.
- Supervision strategy mapping is explicit for each control-plane worker and drives deterministic failure decisions.
- Mailbox mode transitions are explicit, linear, and enforce deterministic control-message rejection once draining begins.
- Overload boundaries are classed (`control-plane`, `data-plane`, `telemetry`, `introspection`, `replay`) and mapped to deterministic actions.

## Verification suite

- `config_budget_validation`
- `runtime_budget_contract`
- `supervision_policy`
- `actor_supervision_wiring`
- `mailbox_mode_transitions`
- `overload_tiering_runtime_scaffold`
- `phase01_runtime_policy_core_doc`
- `phase01_runtime_policy_core_runner`

## Runner

- `scripts/phase01-runtime-policy-core-check.sh`

```bash
bash scripts/phase01-runtime-policy-core-check.sh
```

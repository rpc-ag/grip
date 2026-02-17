# Phase 01 Runtime Foundation Core Closure

This closure completes the Phase 01 engineering core batch:

- `84` core newtypes and invariants with constructors and `TryFrom` validation
- `85` typestate session flow and transition-checked API
- `86` `GripError` taxonomy with subsystem mapping and preserved source chains
- `87` shared runtime `Actor` trait and four-worker control-plane skeleton graph
- `88` deterministic overflow/backpressure mapping with explicit overload responses
- `89` graceful shutdown coordinator with ordered drain and forced-timeout fallback

## Implementation contract

- Domain identifier newtypes reject invalid zero/out-of-range values.
- Typestate API rejects invalid transitions at compile time and runtime transition errors are typed.
- Error taxonomy exports stable operator-facing diagnostic codes and remediation help text.
- Control-plane workers compile against one shared `Actor` trait and run through a bounded runtime graph.
- Overflow paths are deterministic and explicitly mapped to typed overload responses.
- Shutdown flow emits deterministic graceful/forced-timeout outcomes with summary signals.

## Verification suite

- `domain::id::tests` (lib)
- `runtime::actor_graph::tests::core_workers_compile_against_actor_trait` (lib)
- `typestate_api`
- `error_taxonomy`
- `operator_error_snapshot`
- `actor_skeleton_graph`
- `actor_overflow`
- `overload_response_mapping`
- `shutdown_coordinator`
- `phase01_runtime_foundation_core_doc`
- `phase01_runtime_foundation_core_runner`

## Runner

- `scripts/phase01-runtime-foundation-core-check.sh`

```bash
bash scripts/phase01-runtime-foundation-core-check.sh
```

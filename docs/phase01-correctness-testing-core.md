# Phase 01 Correctness Testing Core Closure

This closure completes the Phase 01 testing core batch:

- `101` state-machine unit tests with illegal transition coverage
- `102` actor overflow tests with deterministic bounded-channel behavior
- `103` shutdown integration tests for graceful and forced-timeout paths
- `104` bounded-memory soak harness (short CI profile + long profile contract)
- `105` typestate compile-time/runtime guarantees
- `106` instrumentation coverage for `task_name` and `parent_id`

## Implementation contract

- State-machine tests validate full transition matrix and explicit illegal transition errors.
- Overflow tests validate mailbox reject-on-overflow semantics and stable overload error mapping.
- Shutdown integration tests validate deterministic summary events and timeout handling.
- Soak harness validates queue growth/memory drift thresholds through deterministic profiles.
- Typestate tests enforce compile-time invalid-transition rejection plus legal runtime flow.
- Spawn instrumentation tests enforce runtime task span fields and disallow direct `tokio::spawn` in phase-owned modules.

## Verification suite

- `domain::connection_fsm::tests` (lib)
- `actor_overflow`
- `shutdown_coordinator`
- `bounded_memory_soak`
- `typestate_api`
- `spawn_instrumentation`
- `phase01_correctness_testing_core_doc`
- `phase01_correctness_testing_core_runner`

## Runner

- `scripts/phase01-correctness-testing-core-check.sh`

```bash
bash scripts/phase01-correctness-testing-core-check.sh
```

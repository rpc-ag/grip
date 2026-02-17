# Introspection Execution Guards (Phase 03)

Phase 03 adds a bounded introspection execution path for timeout, cancellation, and runtime budget safety.

## Module

- `src/introspection/execution.rs`
- Types:
  - `BoundedIntrospectionExecutor`
  - `IntrospectionExecutionConfig`
  - `IntrospectionWorkEstimate`
  - `IntrospectionCancellationToken`
  - `IntrospectionExecutionError`

## Contract

- Execution is bounded by explicit concurrency (`max_concurrency`) via a semaphore.
- Every task is bounded by explicit timeout (`task_timeout`).
- Execution admission is bounded by memory and CPU token budgets (`max_memory_mib`, `max_cpu_tokens`).
- Workloads provide deterministic budget estimates (`IntrospectionWorkEstimate`) before execution.
- Cancellation is explicit and propagates through child tokens.
- Timeout, cancellation, and budget outcomes are deterministic and classed as typed errors.

## Deterministic verification coverage

- `introspection_execution_times_out_long_running_tasks`
- `introspection_execution_propagates_parent_cancellation_to_child_token`
- `phase03_introspection_budget_guards_enforce_memory_cpu_and_release_behavior`

Suggested command:

```bash
cargo test --test introspection_execution_guards --test introspection_execution_guards_doc --test phase03_introspection_budget_guards -- --test-threads=1
```

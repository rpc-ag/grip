# Introspection Execution Guards (Phase 03)

Phase 03 adds a bounded introspection execution path for timeout and cancellation safety.

## Module

- `src/introspection/execution.rs`
- Types:
  - `BoundedIntrospectionExecutor`
  - `IntrospectionExecutionConfig`
  - `IntrospectionCancellationToken`
  - `IntrospectionExecutionError`

## Contract

- Execution is bounded by explicit concurrency (`max_concurrency`) via a semaphore.
- Every task is bounded by explicit timeout (`task_timeout`).
- Cancellation is explicit and propagates through child tokens.
- Timeout and cancellation outcomes are deterministic and classed as typed errors.

## Deterministic verification coverage

- `introspection_execution_times_out_long_running_tasks`
- `introspection_execution_propagates_parent_cancellation_to_child_token`

Suggested command:

```bash
cargo test --test introspection_execution_guards --test introspection_execution_guards_doc -- --test-threads=1
```


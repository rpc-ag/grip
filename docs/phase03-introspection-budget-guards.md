# Phase 03 Introspection Budget Guards

This document defines deterministic introspection budget admission controls for concurrency, memory, and CPU pressure.

## Source of truth

- `src/introspection/execution.rs`
- key types:
  - `IntrospectionExecutionConfig`
  - `IntrospectionWorkEstimate`
  - `BoundedIntrospectionExecutor`
  - `IntrospectionBudgetDimension`
  - `IntrospectionExecutionError`

## Guard model

- `max_concurrency`: semaphore-backed slot limit.
- `task_timeout`: hard task execution timeout.
- `max_memory_mib`: admission budget for in-flight introspection workloads.
- `max_cpu_tokens`: admission budget for in-flight introspection workloads.

Workloads are admitted only when all three dimensions can reserve capacity:

- concurrency slot
- memory estimate
- CPU token estimate

If any dimension is over budget, execution is rejected with typed `BudgetExceeded` errors.

## Failure-isolation behavior

- Budget rejection is non-fatal to core data-plane flow.
- Budget reservations are released deterministically on completion, timeout, or cancellation.
- Existing timeout/cancellation behavior remains unchanged.

## Verification and artifacts

- script: `scripts/phase03-introspection-budget-guards-check.sh`
- report:
  - `ci-artifacts/phase03-introspection-budget/phase03-introspection-budget-report.md`

```bash
cargo test --test introspection_execution_guards --test introspection_execution_guards_doc --test phase03_introspection_budget_guards --test phase03_introspection_budget_guards_doc --test phase03_introspection_budget_guards_runner -- --test-threads=1
bash scripts/phase03-introspection-budget-guards-check.sh
```

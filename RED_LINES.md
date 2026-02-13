# Grip Red Lines

This file defines non-negotiable engineering constraints for runtime and hot-path code.

## Runtime safety rules
- No unbounded queues.
- No `.unwrap()` or `.expect()` in runtime paths.
- No lock held across `.await`.
- No blocking operations on async executors.
- No coarse shared-state patterns on hot path (`Arc<Mutex<...>>` anti-pattern).
- Every `tokio::spawn` task must include tracing span fields:
  - `task_name`
  - `parent_id` (always; use `parent_id=\"root\"` when no parent context exists)

## Capacity and overload rules
- All actor/mailbox capacities must derive from global resource budget model.
- Configuration must reject invalid capacity/resource combinations.
- Overload handling must follow tiered strategy:
  - control-plane: reject
  - data-plane: backpressure
  - telemetry: lossy
  - introspection: degrade/drop
  - replay: suspend producer

## Hot-path rules
- No allocation in hot loops without explicit justification comment and benchmark evidence.
- No string formatting/logging in transport read/write tight loops.
- No mutexes in transport parse/route/commit critical path.
- No hidden blocking syscalls in hot path.

## PR checklist (required)
- [ ] Red lines reviewed; no violations introduced.
- [ ] Any exception includes benchmark evidence, `SAFETY`/rationale note, and approved ADR update.
- [ ] Spawn instrumentation fields (`task_name`, `parent_id`) verified on new tasks.
- [ ] Capacity/overload behavior documented for changed actor boundaries.

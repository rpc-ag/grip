# ADR 0006: Actor Ownership and Locking Rules

- Status: accepted
- Date: 2026-02-13

## Context

Phase 01 establishes the shared runtime actor contract for control-plane work. We need one explicit, stable rule set for actor ownership and lock behavior so implementations do not regress into mixed ownership, hidden contention, or shutdown deadlocks.

## Decision

Control-plane actor ownership and locking follow these rules:

1. Actor task ownership is the default mutability model.
   - Each control-plane state domain has one mutable owner actor.
   - Cross-actor reads/writes use typed command/query messages, not direct shared mutable access.

2. Shared concurrent maps are not part of the Phase 01 core path.
   - `DashMap` is disallowed in Phase 01 runtime hot paths unless a superseding ADR and benchmark evidence approve an exception.

3. Lock usage is exception-only and bounded.
   - Locks may be used only for narrow, process-level coordination concerns that cannot be represented as actor ownership.
   - Lock scopes must remain minimal and must not perform blocking I/O.

4. No lock is held across `.await`.
   - Acquire lock, copy/compute required data, drop lock, then perform async calls.
   - Code review and test changes must enforce this invariant.

5. Lock acquisition order is global and consistent when more than one lock is required.
   - `ConfigState` -> `SessionIndex` -> `StreamIndex` -> `PersistenceIndex` -> `IntrospectionIndex`
   - Reverse acquisition order is forbidden to prevent lock-order inversions.

## Consequences

- Actor boundaries stay explicit and auditable.
- Deadlock risk is reduced by a single lock-order policy and no-lock-across-await rule.
- Teams may need to refactor convenience shared state into actor command/query paths.
- Any future exception path becomes visible as ADR-governed technical debt, not silent drift.

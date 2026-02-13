# ADR 0005: Global Resource Budget Derivation Contract

- Status: accepted
- Date: 2026-02-13

## Context
Per-actor bounded queues can still produce aggregate memory/FD blowups if capacities are set independently.

## Decision
Define top-level resource ceilings and derive actor capacities from them:

- max concurrent sessions
- max streams per session
- max inflight frames per stream
- node memory soft/hard budget
- FD budget

Rules:
- Config rejects invalid combinations at startup.
- Runtime exports guardrail metrics and degraded-mode transitions when thresholds are exceeded.
- Capacity changes require ADR or documented derivation update.

## Consequences
- Predictable aggregate memory and descriptor usage.
- Reduces risk of hidden capacity explosions.
- Requires disciplined config validation and budget math tests.

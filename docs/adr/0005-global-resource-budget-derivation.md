# ADR 0005: Global Resource Budget Derivation Contract

- Status: accepted
- Date: 2026-02-13

## Context
Per-actor bounded queues can still produce aggregate memory/FD blowups if capacities are set independently.

## Decision
Define top-level resource ceilings and derive actor capacities from them.

## Budget Inputs
- `S` = max concurrent sessions
- `P` = max streams per session
- `F` = max in-flight frames per stream
- `B_frame` = average frame bytes used for reservation math
- `Q_i` = queue capacity for boundary `i`
- `M_i` = average message bytes for boundary `i`
- `FD_base` = process baseline file descriptors
- `FD_session` = file descriptors per session
- `FD_stream` = file descriptors per active stream
- `memory_soft_limit_bytes`, `memory_hard_limit_bytes`, `fd_budget`

## Derivation Formulas
1. Stream envelope:
   - `active_streams = S * P`
2. Frame reservation:
   - `frame_bytes = active_streams * F * B_frame`
3. Queue reservation:
   - `queue_bytes = sum(Q_i * M_i)`
4. Memory requirement:
   - `memory_required = frame_bytes + queue_bytes + runtime_headroom_bytes`
   - `memory_soft_limit_bytes >= memory_required`
   - `memory_hard_limit_bytes >= ceil(memory_soft_limit_bytes * 1.20)`
5. Descriptor requirement:
   - `fd_required = FD_base + (S * FD_session) + (active_streams * FD_stream)`
   - `fd_required <= fd_budget`

## Enforcement Rules
- Config loader rejects invalid combinations at startup.
- Runtime exports guardrail metrics and degraded-mode transitions when thresholds are exceeded.
- Capacity changes require ADR update or documented derivation revision with updated tests.
- Budget validation is deterministic and side-effect free (same inputs, same accept/reject outcome).

## Consequences
- Predictable aggregate memory and descriptor usage.
- Reduces risk of hidden capacity explosions.
- Requires disciplined config validation and budget math tests.

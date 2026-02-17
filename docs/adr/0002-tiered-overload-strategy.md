# ADR 0002: Tiered Overload Strategy

- Status: accepted
- Date: 2026-02-13

## Context
Uniform overload handling does not preserve system priorities. Control-plane correctness, data-plane continuity, telemetry cost control, introspection liveness, and replay consistency have different failure costs. The runtime requires one deterministic overload policy per boundary class.

## Decision
Adopt tiered overload behavior by boundary class:

| Boundary class | Overload behavior | Primary signal | Recovery contract |
|---|---|---|---|
| `control-plane` | Reject-on-overflow (`try_send`/bounded queue reject) | Typed runtime error (`RuntimeError::MailboxOverflow`) with actor-specific code | Caller retries with bounded backoff or reduces ingress rate. |
| `data-plane` | Backpressure (bounded await on credits/capacity) | Latency growth + queue depth saturation metrics | Sender waits; no unordered best-effort drops in core transport path. |
| `telemetry` | Lossy shedding for non-critical events | Drop counters + sampled warning events | Preserve service health by dropping low-priority telemetry first. |
| `introspection` | Degrade/drop diagnostic payloads under pressure | Degraded-mode signal and queue saturation metrics | Keep core runtime responsive; introspection is explicitly best-effort. |
| `replay` | Suspend producers/readers until replay window budget is available | Replay window saturation signal | Resume when replay budget re-enters admissible range. |

Every bounded queue boundary must declare its overload class.

## Required Invariants
- No silent drops on control-plane boundaries.
- Overload outcomes are deterministic and typed (no panic paths for expected pressure events).
- New boundary integrations must document class selection and operator-visible signals.

## Consequences
- Preserves correctness-critical behavior under pressure.
- Makes degradation deterministic and observable across actor/runtime boundaries.
- Requires boundary owners to maintain explicit overload mapping as part of interface contracts.

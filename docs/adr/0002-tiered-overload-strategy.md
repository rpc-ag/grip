# ADR 0002: Tiered Overload Strategy

- Status: accepted
- Date: 2026-02-13

## Context
Uniform overload handling does not preserve system priorities. Control-plane correctness, data-plane continuity, and telemetry quality have different failure costs.

## Decision
Adopt tiered overload behavior by boundary class:

- control-plane: reject with explicit overload error
- data-plane: apply backpressure
- telemetry: lossy with dropped counters
- introspection: degrade/drop
- replay: suspend producer

## Consequences
- Preserves critical behavior under pressure.
- Makes degradation deterministic and observable.
- Requires class-aware overload mapping for every new queue boundary.

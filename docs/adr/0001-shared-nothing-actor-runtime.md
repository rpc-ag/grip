# ADR 0001: Shared-Nothing Actor Runtime

- Status: accepted
- Date: 2026-02-13

## Context
Low-latency control/data-plane workloads suffer from lock contention and tail-latency spikes when state is shared broadly (`Arc<Mutex<_>>`, coarse maps, lock convoys).

## Decision
Use a shared-nothing actor model for control-plane state ownership.

Rules:
- One mutable owner per actor state domain.
- Bounded inboxes only.
- Explicit supervision strategy per actor.
- Explicit mailbox mode transitions (`Running -> Draining -> RejectingNew -> Stopped`).

## Consequences
- Better tail-latency stability and predictable memory behavior.
- Requires stricter command/event contract design.
- Increases early upfront design effort but reduces production deadlock/fairness incidents.

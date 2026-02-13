# ADR 0004: Persistence Engine Choice (redb)

- Status: accepted
- Date: 2026-02-13

## Context
The control-plane requires embedded persistence with predictable local durability characteristics and simple operational footprint.

## Decision
Use `redb` as the primary embedded persistence engine with actor-owned serialized writes.

Policy:
- Writes funnel through persistence actor.
- Commit batching controlled by explicit `CommitPolicy`.
- Replay is streaming-first with bounded windows and hard request caps.

## Consequences
- Operational simplicity for self-hosted deployments.
- Predictable ownership and backpressure behavior.
- Requires explicit benchmarking/tuning of commit policy per profile.

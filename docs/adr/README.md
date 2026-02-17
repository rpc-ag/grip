# Architecture Decision Records (ADR)

This directory captures durable architecture choices and the rationale behind them.

## Process
- Use one ADR per major decision.
- Prefer incremental ADRs over editing history-heavy ADRs.
- If a decision changes, add a superseding ADR and link both.
- Keep ADRs implementation-neutral where possible and link concrete tickets in phase plans.
- Start new records from the template: [0000 ADR Template](./0000-adr-template.md).
- Follow the authoring and update policy: [ADR Authoring Guide and Update Policy](./authoring-guide.md).

## ADR status values
- `accepted`
- `proposed`
- `superseded`
- `rejected`

## Index
- [0001 - Shared-Nothing Actor Runtime](./0001-shared-nothing-actor-runtime.md)
- [0002 - Tiered Overload Strategy](./0002-tiered-overload-strategy.md)
- [0003 - Data-Plane Serialization via rkyv + bytecheck](./0003-data-plane-rkyv-bytecheck.md)
- [0004 - Persistence Engine Choice (redb)](./0004-persistence-engine-redb.md)
- [0005 - Global Resource Budget Derivation Contract](./0005-global-resource-budget-derivation.md)
- [0006 - Actor Ownership and Locking Rules](./0006-actor-ownership-and-locking-rules.md)
- [0007 - Supervision Policy and Escalation Semantics](./0007-supervision-policy-and-escalation.md)

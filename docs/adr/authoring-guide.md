# ADR Authoring Guide and Update Policy

This guide defines how to author, review, and update Architecture Decision Records (ADRs) in this repository.

## When to write an ADR

Create an ADR for any change that affects architecture, invariants, operational behavior, or long-term maintenance tradeoffs. Typical triggers:

- actor/runtime model changes
- transport/persistence format or contract changes
- overload/backpressure policy changes
- dependency replacements gated by benchmark or correctness evidence
- deviations from binding plan decisions or implementation notes

If in doubt, write an ADR.

## Authoring workflow

1. Copy the template:

```bash
cp docs/adr/0000-adr-template.md docs/adr/NNNN-short-title.md
```

2. Pick the next numeric ADR id (`NNNN`) in sequence; never reuse ids.
3. Fill required sections: `Context`, `Decision`, and `Consequences`.
4. Set metadata:
   - `Status`: `proposed`, `accepted`, `superseded`, or `rejected`
   - `Date`: `YYYY-MM-DD`
5. Link related plan ticket(s), PR(s), and benchmark or incident evidence where applicable.
6. Add the ADR to the index in `docs/adr/README.md` in the same change.

## Review checklist

- Decision statement is concrete and testable.
- Tradeoffs and operational consequences are explicit.
- Migration or rollout implications are stated when behavior changes.
- Cross-references (superseded ADRs, plan tickets, PRs) are present.
- Red-line and CTO decision impacts are called out explicitly.

## Update policy

- Accepted ADRs are append-only historical records; do not rewrite past decisions.
- Behavior changes require a new ADR that supersedes the old one.
- When superseding:
  - mark prior ADR status as `superseded`
  - link old/new ADRs to each other
  - describe migration impact in the new ADR consequences
- Minor non-semantic fixes (typos, broken links) are allowed in-place.
- Do not rename or delete published ADR ids.
- Keep `docs/adr/README.md` index current in every ADR add/supersede change.

## Status transitions

- `proposed` -> `accepted` after review and approval
- `proposed` -> `rejected` if not adopted
- `accepted` -> `superseded` only via a newer accepted ADR


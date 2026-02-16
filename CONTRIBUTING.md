# Contributing

## Non-negotiable rules
Read and follow `RED_LINES.md` before sending a PR.

## Architecture changes
- Significant architecture decisions require an ADR update in `docs/adr/`.
- If superseding an ADR, add a new ADR and link the previous one.

## Hot-path audit rule
Treat these modules as hot path:
- transport read/write
- frame parse
- routing
- persistence commit

For hot-path changes, PR description must include:
- allocation impact summary
- latency impact summary
- lock usage statement (must remain lock-free on critical path)
- instrumentation change summary (if any)

## PR checklist
- [ ] `RED_LINES.md` rules reviewed and satisfied.
- [ ] Relevant ADRs updated (if architecture changed).
- [ ] New spawned tasks include `task_name` and `parent_id` tracing fields.
- [ ] Capacity/overload behavior documented for changed queue boundaries.

## Phase 03 property/fuzz ownership

For property/fuzz triage ownership and regression expectations, follow:

- `docs/phase03-fuzz-property-ownership.md`

Execute the plan from `plan/` one task at a time, with strict progress tracking.

Workflow:
1. Read in this order before doing any code:
    - `plan/phases-index.md`
    - `plan/cto-decisions-2026-02-13.md` (binding decisions)
    - `plan/task-implementation-notes-2026-02-13.md` (default implementation rules)

2. Determine active phase and source file:
    - Phase 00: `plan/phase-00-oss-mvp.md`
    - Phase 01: `plan/phase-01-correctness-kernel-expanded.md`
    - Phase 02: `plan/phase-02-transport-persistence-expanded.md` (only after Phase 01 foundations are done)
    - Phase 03: `plan/phase-03-introspection-observability-expanded.md` (only after Phase 01+02)
    - Phase 04: `plan/phase-04-perfect-oss-alternative-expanded.md` (only after Phase 01-03)
    - Always pick the earliest phase with unchecked `[ ]` work that is not blocked.

3. Pick exactly one task:
    - Choose the first unchecked `Ticket:` (or unchecked work item in Phase 00) that is unblocked.
    - If blocked, record blocker and pick the next unblocked task.

4. Implement as a thin vertical slice:
    - Include code + tests + docs needed for that task.
    - Respect deliverable/verify text in the task line.
    - Do not batch multiple tasks in one run.

5. Mark completion only when truly done:
    - In the phase file, change that task from `[ ]` to `[x]`.
    - Append proof to the same line: `(done YYYY-MM-DD, commit <sha>, tests: <command/result>)`.
    - Mark related `Definition of Done` checkbox `[x]` only when fully satisfied.

6. Maintain progress ledger:
    - Create/update `plan/progress-log.md` with one row per completed task:
      `| Date | Phase | Task | Commit | Verification |`
    - Use absolute dates (YYYY-MM-DD), not “today/yesterday”.

7. End each run with a short report:
    - Task completed
    - Files changed
    - Tests run/results
    - Next recommended task (first unchecked unblocked item)

Hard rules:
- Never mark a task complete without implementation evidence and verification.
- Treat CTO decisions and task-implementation notes as mandatory unless an ADR explicitly overrides them.
- Keep the plan files as the single source of truth for progress.
# Phase 03 Release Gate Workflow

Phase 03 adds a release workflow that blocks release progression when budget gates fail.

## Workflow

- File: `.github/workflows/phase03-release-gate.yml`
- Workflow name: `phase03-release-gate`
- Triggers:
  - `push` to `main`
  - `workflow_dispatch`

## Gate contract

- Job `release-gate` runs:
  - `PHASE03_BUDGET_SCALE=1`
  - `PHASE03_BUDGET_HARD_LIMIT_MIB=256`
  - `PHASE03_BUDGET_REPORT_PATH=ci-artifacts/phase03-release-gate/phase03-budget-gate-report.md`
  - `scripts/phase03-budget-gate-load.sh`
- On failure, artifacts are uploaded as `phase03-release-gate-failure-traces` with `retention-days: 14`.
- Job `release-candidate` has `needs: release-gate`, so release progression is blocked when the gate fails.

## Synthetic blocking drill

Use this command to validate blocking behavior with an intentionally impossible budget:

```bash
bash scripts/phase03-release-gate-block-drill.sh
```

The drill forces `PHASE03_BUDGET_HARD_LIMIT_MIB=1` and succeeds only if the budget gate fails, proving release would be blocked.

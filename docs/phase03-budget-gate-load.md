# Phase 03 Budget Gate Load Scenarios

Phase 03 requires reproducible load scenarios and a generated report for p99 latency and memory budget gates.

## Runner script

- `scripts/phase03-budget-gate-load.sh`

## Generated report artifact

- Default path: `ci-artifacts/phase03-budget/phase03-budget-gate-report.md`
- Override with `PHASE03_BUDGET_REPORT_PATH`.

## Tunable inputs

- `PHASE03_BUDGET_SCALE` (default `1`)
- `PHASE03_BUDGET_HARD_LIMIT_MIB` (default `256`)
- `PHASE03_BUDGET_REPORT_PATH` (default path above)

## Budgets checked

- stream open p99 `<= 150ms`
- frame decode p99 `<= 8ms`
- persistence commit p99 `<= 30ms`
- replay first-byte p99 `<= 200ms`
- memory peak ratio `<= 0.70` of hard limit

## Verification command

```bash
PHASE03_BUDGET_SCALE=1 PHASE03_BUDGET_HARD_LIMIT_MIB=256 \
  PHASE03_BUDGET_REPORT_PATH=ci-artifacts/phase03-budget/phase03-budget-gate-report.md \
  scripts/phase03-budget-gate-load.sh
```

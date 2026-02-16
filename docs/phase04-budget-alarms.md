# Phase 04 Budget Alarms Governance

Phase 04 budget alarms use fixed governance rules:

- warn-only calibration for the first 14 days per new gate
- hard-block enforcement after calibration
- hard-block only when baseline coverage is present
- exception workflow requires dual approval (engineering owner + on-call SRE)
- exception TTL is maximum 7-day
- max 2 active exceptions per gate class

## Runtime governance model

- `src/domain/budget_alarm_governance.rs`
- Core types:
  - `BudgetAlarmGovernanceThresholds`
  - `BudgetAlarmObservation`
  - `BudgetAlarmExceptionRequest`
  - `BudgetAlarmExceptionRegistry`
  - `BudgetAlarmEvaluation`

## Default thresholds

- warn-only calibration window: `14 days`
- exception ttl max: `7 days`
- max active exceptions per gate class: `2`

## Runner script

- `scripts/phase04-budget-alarm-check.sh`
- Artifacts:
  - `ci-artifacts/phase04-budget-alarms/phase04-budget-alarms-tests.log`
  - `ci-artifacts/phase04-budget-alarms/phase04-budget-alarms-report.md`

## Verification

```bash
cargo test --test phase04_budget_alarm_governance --test phase04_budget_alarm_runner --test phase04_budget_alarm_doc -- --test-threads=1
bash scripts/phase04-budget-alarm-check.sh
```

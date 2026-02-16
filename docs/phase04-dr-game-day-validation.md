# Phase 04 DR Game Day Validation

This document defines automated validation of disaster-recovery objectives via scheduled game days.

## Fixed objectives

- OSS reference:
  - `RTO <= 30m`
  - `RPO <= 15m`
- Enterprise reference:
  - `RTO <= 10m`
  - `RPO <= 5m`

## Scheduled game-day contract

- Game days are validated against a required cadence interval.
- Validation fails when the latest game day is stale relative to the configured schedule.
- Validation fails when observed RTO/RPO exceed objective thresholds.

## Implementation

- `src/domain/dr_game_day.rs`
- Primary types:
  - `GameDayValidator`
  - `GameDayObservation`
  - `GameDayCadence`
  - `GameDayValidationResult`
  - `ValidationFailure`

## Automation

- Script: `scripts/phase04-dr-game-day-validation.sh`
- Default artifacts:
  - `ci-artifacts/phase04-dr-game-day/phase04-dr-game-day-tests.log`
  - `ci-artifacts/phase04-dr-game-day/phase04-dr-game-day-report.md`

## Verification

```bash
cargo test --test phase04_dr_game_day_validation --test phase04_dr_game_day_validation_runner --test phase04_dr_game_day_validation_doc -- --test-threads=1
bash scripts/phase04-dr-game-day-validation.sh
```

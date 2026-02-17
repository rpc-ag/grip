# Phase 03 Deterministic Chaos Usage Guide

This guide defines deterministic chaos mode operations for observability stress validation.

## Seed management

- Every chaos run must set an explicit seed.
- The same seed and config must produce the same injection timeline.
- Recommended seed source:
  - CI smoke: fixed seed per workflow (`20260216` default in this repo)
  - Nightly: date-derived seed, persisted in artifacts for replay

## Injection model

Chaos hooks are selected per step from a deterministic timeline:

- delay/drop/reset/slow-storage
- each operation has a bounded probability budget
- total probability budget must remain <= `100%`

## Replay workflow

1. Capture seed + probability/budget config from failure artifacts.
2. Re-run with identical config in local or staging.
3. Compare emitted timelines; mismatches indicate nondeterminism bug.
4. Keep regression seed in test corpus when issue is confirmed.

## Safety constraints

- Keep deterministic chaos opt-in and profile-gated.
- Preserve core data-plane continuity during chaos campaigns.
- Escalate only if process-safety signals are observed.

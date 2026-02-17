# Phase 03 Chaos Profile Jobs

Phase 03 requires a seeded chaos profile pipeline in nightly reliability automation.

## Workflow

- File: `.github/workflows/phase03-chaos-profile-jobs.yml`
- Workflow name: `phase03-chaos-profile-jobs`
- Triggers:
  - `schedule` (nightly)
  - `workflow_dispatch` (manual replay with explicit seed input)

## Seeded chaos contract

- Every run sets an explicit deterministic seed.
- Manual runs accept `chaos_seed` input for exact replay.
- Nightly default seed is `20260216` when no explicit input is provided.
- Seed is captured in `ci-artifacts/phase03-chaos-profile/chaos-seed.txt`.

## Execution

- Job `chaos-nightly` runs:
  - `ARTIFACT_DIR=ci-artifacts/phase03-chaos-profile`
  - `PHASE03_RESILIENCE_CHAOS_SEED=<seed>`
  - `scripts/phase03-introspection-resilience-check.sh`
- Logs and reports are stored in `ci-artifacts/phase03-chaos-profile/`.

## Verification command

```bash
ARTIFACT_DIR=ci-artifacts/phase03-chaos-profile \
  PHASE03_RESILIENCE_CHAOS_SEED=20260216 \
  scripts/phase03-introspection-resilience-check.sh
```

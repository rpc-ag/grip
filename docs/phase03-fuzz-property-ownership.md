# Phase 03 Fuzz/Property Ownership, Triage, and Regression Policy

This policy defines who owns Phase 03 property/fuzz signals and how failures are triaged and
converted into regression coverage.

## Scope

- `proptest` invariants:
  - `tests/protocol_state_invariants_proptest.rs`
- parser fuzz jobs:
  - `scripts/phase03-nightly-parser-fuzz.sh`
- bolero scenario jobs:
  - `scripts/phase03-bolero-scenarios.sh`
- CI/nightly workflow orchestration:
  - `.github/workflows/phase03-property-fuzz-jobs.yml`

## Ownership model

- Primary owner: Runtime maintainers for `introspection`, transport decode boundaries, and state
  transition invariants.
- Secondary owner: Release/on-call engineer for CI/nightly failure intake and escalation.
- Required reviewers for failure closure:
  - one runtime/code owner for the failing invariant or fuzz target
  - one operator/reliability reviewer when release-gate impact is present

## Triage policy

1. Reproduce with the exact command, seed, and artifact path from CI/nightly logs.
2. Classify the failure:
  - `deterministic_bug`: reproduces with fixed seed/corpus input
  - `flaky_harness`: non-deterministic harness/environment issue
  - `infra_failure`: toolchain/runner/system issue outside product logic
3. Set severity:
  - `release_blocking`: memory safety, panic/abort/OOM, data corruption, or invariant break in
    release-gated paths
  - `high`: repeatable correctness issue without immediate safety impact
  - `normal`: flaky or low-impact issue with bounded blast radius
4. Open a tracked issue with:
  - failing command
  - seed/crash artifact path
  - failure class and severity
  - owner and target fix window

## Regression policy

- Every `deterministic_bug` must land with a permanent regression test before closure.
- Regression encoding rules:
  - `proptest` failures: preserve minimized failing case and keep fixed-seed reproducibility in CI.
  - parser fuzz failures: store crash/minimized artifact under `ci-artifacts/` lineage and promote
    to corpus when valid.
  - bolero failures: keep reduced corpus case from `cargo bolero reduce` and add targeted assertions
    in the relevant scenario suite.
- Issue closure requires:
  - passing CI smoke property/fuzz suite
  - one successful nightly rerun after fix merge (or an explicit owner-approved defer note)

## Escalation

- Release-blocking failures page the on-call engineer and are handled before release progression.
- If ownership is unclear, default assignment goes to runtime maintainers; reassignment must be
  explicit in the issue.

## Reference

- Contributor entrypoint: `CONTRIBUTING.md`
- Workflow execution details: `docs/phase03-property-fuzz-jobs.md`

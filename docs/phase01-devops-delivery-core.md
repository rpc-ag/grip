# Phase 01 DevOps Delivery Core Closure

This closure completes the Phase 01 delivery batch:

- `114` CI formatting/lint gates for `cargo fmt --check` and `cargo clippy -D warnings`
- `115` explicit overflow-check CI test profile (`ci-overflow`)
- `116` shutdown/overflow trace artifact capture on CI failures
- `117` local async-debug profile wiring and `tokio-console` runbook

## Implementation contract

- CI blocks merges when `fmt`/`clippy` fail.
- CI test execution uses explicit overflow-check profile (`[profile.ci-overflow]`).
- CI captures `shutdown_coordinator` and `actor_overflow` logs in `ci-artifacts/` and uploads them on failure.
- Async-debug runtime profile contract remains documented with local `tokio-console` workflow.

## Verification suite

- `rust_house_gates_ci`
- `async_debug_profile_tooling`
- `feature_profiles_doc`
- `phase01_devops_delivery_core_doc`
- `phase01_devops_delivery_core_runner`

## Runner

- `scripts/phase01-devops-delivery-core-check.sh`

```bash
bash scripts/phase01-devops-delivery-core-check.sh
```

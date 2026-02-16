# Phase 04 DR Runbook Automation

This runbook defines the automated dry-run contract for multi-region disaster recovery operations.

## Scope

- Region evacuation
- Traffic cutover
- Region rejoin

## Automation entrypoint

- Script: `scripts/phase04-dr-runbook-dry-run.sh`
- Default artifact directory: `ci-artifacts/phase04-dr-runbook`
- Default report path: `ci-artifacts/phase04-dr-runbook/phase04-dr-runbook-dry-run-report.md`

## Drill behavior contract

The dry run must validate all three operations:

1. Evacuation: primary region marked unhealthy and removed from active routing.
2. Cutover: traffic is routed to the designated healthy region.
3. Rejoin: recovered primary region is restored to active routing.

The drill relies on:

- `tests/phase04_dr_runbook_automation.rs`
- `tests/phase04_region_registry_health_dissemination.rs`
- `tests/phase04_weighted_routing_strategy.rs`

## Run command

```bash
bash scripts/phase04-dr-runbook-dry-run.sh
```

## Expected artifacts

- `ci-artifacts/phase04-dr-runbook/phase04-dr-runbook-tests.log`
- `ci-artifacts/phase04-dr-runbook/phase04-dr-runbook-dry-run-report.md`

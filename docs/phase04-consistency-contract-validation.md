# Phase 04 Consistency Contract Validation

This document defines consistency-contract validation by data class under partition and failover scenarios.

## Data classes

- `Strong`: all replicas must match exactly (version + digest) across regions.
- `Eventual`: replicas may diverge temporarily but must converge within configured window.
- `NonReplicated`: data is authoritative in one region only; replicas outside authority must remain empty.

## Failure scenarios covered

- Partition validation
- Failover validation

## Implementation

- `src/domain/consistency_contract.rs`
- Primary types:
  - `ConsistencyContractValidator`
  - `ConsistencyValidationConfig`
  - `ConsistencyScenario`
  - `DataClass`
  - `ConsistencyFailure`
  - `ReplicaSnapshot`

## Automation

- Script: `scripts/phase04-consistency-contract-validation.sh`
- Default artifacts:
  - `ci-artifacts/phase04-consistency-contract/phase04-consistency-contract-tests.log`
  - `ci-artifacts/phase04-consistency-contract/phase04-consistency-contract-report.md`

## Verification

```bash
cargo test --test phase04_consistency_contract_validation --test phase04_consistency_contract_validation_runner --test phase04_consistency_contract_validation_doc -- --test-threads=1
bash scripts/phase04-consistency-contract-validation.sh
```

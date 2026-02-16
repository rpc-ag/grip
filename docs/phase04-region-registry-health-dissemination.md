# Phase 04 Region Registry and Health Dissemination

This document defines the Phase 04 Track B baseline for region-health dissemination to routing nodes.

## Fixed thresholds

- Propagation p99 budget: `<= 5s`.
- Stale-health cutoff: `15s`.
- Health state older than the stale cutoff is excluded from the primary routing set.

## Implementation

- `src/domain/region_registry.rs`
- Primary types:
  - `RegionRegistry`
  - `RegionRegistryThresholds`
  - `RegionId`
  - `RoutingNodeId`
  - `RegionHealthUpdate`
  - `RegionRoutingEntry`

## Behavior contract

- Region health updates are recorded with a sequence and observed timestamp.
- Dissemination to each routing node is independent (`disseminate_to_node`).
- Propagation lag samples are tracked and summarized as p99 via `propagation_p99`.
- `is_propagation_within_budget` enforces the `<= 5s` p99 gate.
- `routing_regions_for_node` excludes stale region health older than `15s`.

## Verification

```bash
cargo test --test phase04_region_registry_health_dissemination --test phase04_region_registry_health_dissemination_doc -- --test-threads=1
```

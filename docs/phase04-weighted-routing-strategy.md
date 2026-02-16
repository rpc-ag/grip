# Phase 04 Weighted Routing Strategy

This document defines the Phase 04 Track B weighted routing strategy with failover tiers and brownout behavior.

## Inputs

- Health-filtered region state from `RegionRoutingEntry`.
- Per-region policy:
  - failover tier (`FailoverTier`)
  - route weight (`WeightedRoutePolicy`)
- Brownout mode (`BrownoutMode`) with degraded-weight penalty policy.

## Behavior contract

- Tiered failover:
  - routing selects the lowest available failover tier with eligible regions.
- Weighted routing:
  - within the selected tier, routing chooses the highest effective weight deterministically.
- Brownout:
  - when `BrownoutMode::Enabled`, degraded regions are penalized by configured percent before weighted selection.
- Health filtering:
  - unhealthy regions are excluded.
  - stale entries older than cutoff (`15s`) are excluded.

## Implementation

- `src/domain/weighted_routing.rs`
- Primary types:
  - `WeightedRoutingStrategy`
  - `WeightedRoutePolicy`
  - `FailoverTier`
  - `BrownoutConfig`
  - `RoutingReasonCode`

## Verification

```bash
cargo test --test phase04_weighted_routing_strategy --test phase04_weighted_routing_strategy_doc -- --test-threads=1
```

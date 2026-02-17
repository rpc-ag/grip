use grip::domain::region_registry::{RegionHealthStatus, RegionId, RegionRoutingEntry};
use grip::domain::weighted_routing::{
    BrownoutConfig, BrownoutMode, FailoverTier, RoutingReasonCode, WeightedRoutePolicy,
    WeightedRoutingError, WeightedRoutingStrategy,
};
use std::time::{Duration, SystemTime};

fn entry(
    region: &str,
    status: RegionHealthStatus,
    observed_at: SystemTime,
    age: Duration,
) -> RegionRoutingEntry {
    RegionRoutingEntry {
        region_id: RegionId::new(region).expect("region id"),
        status,
        observed_at,
        age,
    }
}

#[test]
fn weighted_routing_prefers_highest_weight_within_primary_tier() {
    let mut strategy =
        WeightedRoutingStrategy::new(Duration::from_secs(15)).expect("strategy should initialize");
    strategy.set_route_policy(
        RegionId::new("us-east-1").expect("region id"),
        WeightedRoutePolicy::new(FailoverTier::new(1).expect("tier"), 80).expect("policy"),
    );
    strategy.set_route_policy(
        RegionId::new("eu-west-1").expect("region id"),
        WeightedRoutePolicy::new(FailoverTier::new(1).expect("tier"), 20).expect("policy"),
    );

    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
    let decision = strategy.choose_region(
        &[
            entry(
                "us-east-1",
                RegionHealthStatus::Healthy,
                now,
                Duration::from_secs(3),
            ),
            entry(
                "eu-west-1",
                RegionHealthStatus::Healthy,
                now,
                Duration::from_secs(3),
            ),
        ],
        BrownoutMode::Disabled,
    );

    assert_eq!(
        decision.selected_region_id,
        Some(RegionId::new("us-east-1").expect("region id"))
    );
    assert_eq!(
        decision.selected_tier,
        Some(FailoverTier::new(1).expect("tier"))
    );
    assert_eq!(decision.effective_weight, Some(80));
    assert_eq!(decision.reason_code, RoutingReasonCode::WeightedPrimary);
}

#[test]
fn weighted_routing_supports_failover_tiers_when_primary_is_unavailable() {
    let mut strategy =
        WeightedRoutingStrategy::new(Duration::from_secs(15)).expect("strategy should initialize");
    strategy.set_route_policy(
        RegionId::new("us-east-1").expect("region id"),
        WeightedRoutePolicy::new(FailoverTier::new(1).expect("tier"), 90).expect("policy"),
    );
    strategy.set_route_policy(
        RegionId::new("us-west-2").expect("region id"),
        WeightedRoutePolicy::new(FailoverTier::new(2).expect("tier"), 70).expect("policy"),
    );

    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(2_000_000);
    let decision = strategy.choose_region(
        &[
            entry(
                "us-east-1",
                RegionHealthStatus::Unhealthy,
                now,
                Duration::from_secs(1),
            ),
            entry(
                "us-west-2",
                RegionHealthStatus::Healthy,
                now,
                Duration::from_secs(1),
            ),
        ],
        BrownoutMode::Disabled,
    );

    assert_eq!(
        decision.selected_region_id,
        Some(RegionId::new("us-west-2").expect("region id"))
    );
    assert_eq!(
        decision.selected_tier,
        Some(FailoverTier::new(2).expect("tier"))
    );
    assert_eq!(
        decision.reason_code,
        RoutingReasonCode::FailoverTierEscalation
    );
}

#[test]
fn weighted_routing_applies_brownout_penalty_to_degraded_regions() {
    let mut strategy = WeightedRoutingStrategy::with_brownout_config(
        Duration::from_secs(15),
        BrownoutConfig::new(25).expect("brownout config"),
    )
    .expect("strategy should initialize");
    strategy.set_route_policy(
        RegionId::new("degraded-primary").expect("region id"),
        WeightedRoutePolicy::new(FailoverTier::new(1).expect("tier"), 100).expect("policy"),
    );
    strategy.set_route_policy(
        RegionId::new("healthy-primary").expect("region id"),
        WeightedRoutePolicy::new(FailoverTier::new(1).expect("tier"), 40).expect("policy"),
    );

    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(3_000_000);
    let normal = strategy.choose_region(
        &[
            entry(
                "degraded-primary",
                RegionHealthStatus::Degraded,
                now,
                Duration::from_secs(2),
            ),
            entry(
                "healthy-primary",
                RegionHealthStatus::Healthy,
                now,
                Duration::from_secs(2),
            ),
        ],
        BrownoutMode::Disabled,
    );
    assert_eq!(
        normal.selected_region_id,
        Some(RegionId::new("degraded-primary").expect("region id"))
    );

    let brownout = strategy.choose_region(
        &[
            entry(
                "degraded-primary",
                RegionHealthStatus::Degraded,
                now,
                Duration::from_secs(2),
            ),
            entry(
                "healthy-primary",
                RegionHealthStatus::Healthy,
                now,
                Duration::from_secs(2),
            ),
        ],
        BrownoutMode::Enabled,
    );
    assert_eq!(
        brownout.selected_region_id,
        Some(RegionId::new("healthy-primary").expect("region id"))
    );
    assert_eq!(
        brownout.reason_code,
        RoutingReasonCode::BrownoutHealthyPreference
    );
}

#[test]
fn weighted_routing_excludes_stale_entries_and_reports_no_eligible_region() {
    let mut strategy =
        WeightedRoutingStrategy::new(Duration::from_secs(15)).expect("strategy should initialize");
    strategy.set_route_policy(
        RegionId::new("stale-primary").expect("region id"),
        WeightedRoutePolicy::new(FailoverTier::new(1).expect("tier"), 50).expect("policy"),
    );

    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(4_000_000);
    let decision = strategy.choose_region(
        &[entry(
            "stale-primary",
            RegionHealthStatus::Healthy,
            now,
            Duration::from_secs(16),
        )],
        BrownoutMode::Disabled,
    );

    assert_eq!(decision.selected_region_id, None);
    assert_eq!(decision.selected_tier, None);
    assert_eq!(decision.effective_weight, None);
    assert_eq!(decision.reason_code, RoutingReasonCode::NoEligibleRegion);
}

#[test]
fn weighted_routing_validates_strategy_and_policy_configuration() {
    assert!(matches!(
        WeightedRoutingStrategy::new(Duration::ZERO),
        Err(WeightedRoutingError::InvalidStaleHealthCutoff)
    ));
    assert!(matches!(
        FailoverTier::new(0),
        Err(WeightedRoutingError::InvalidFailoverTier)
    ));
    assert!(matches!(
        WeightedRoutePolicy::new(FailoverTier::new(1).expect("tier"), 0),
        Err(WeightedRoutingError::InvalidRouteWeight)
    ));
    assert!(matches!(
        BrownoutConfig::new(0),
        Err(WeightedRoutingError::InvalidBrownoutPercent)
    ));
    assert!(matches!(
        BrownoutConfig::new(101),
        Err(WeightedRoutingError::InvalidBrownoutPercent)
    ));
}

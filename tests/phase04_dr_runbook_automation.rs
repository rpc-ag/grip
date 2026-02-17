use grip::domain::region_registry::{RegionHealthStatus, RegionId, RegionRegistry, RoutingNodeId};
use grip::domain::weighted_routing::{
    BrownoutMode, FailoverTier, RoutingReasonCode, WeightedRoutePolicy, WeightedRoutingStrategy,
};
use std::time::{Duration, SystemTime};

#[test]
fn phase04_dr_runbook_drill_covers_evacuation_cutover_and_rejoin() {
    let mut registry = RegionRegistry::default();
    let mut strategy =
        WeightedRoutingStrategy::new(Duration::from_secs(15)).expect("routing strategy");
    let node = RoutingNodeId::new("router-dr-a").expect("node id");

    let primary_region = RegionId::new("us-east-1").expect("region id");
    let secondary_region = RegionId::new("us-west-2").expect("region id");
    let baseline = SystemTime::UNIX_EPOCH + Duration::from_secs(9_000_000);

    strategy.set_route_policy(
        primary_region.clone(),
        WeightedRoutePolicy::new(FailoverTier::new(1).expect("tier"), 90).expect("policy"),
    );
    strategy.set_route_policy(
        secondary_region.clone(),
        WeightedRoutePolicy::new(FailoverTier::new(2).expect("tier"), 70).expect("policy"),
    );

    registry
        .record_region_health(
            primary_region.clone(),
            RegionHealthStatus::Healthy,
            baseline,
        )
        .expect("primary health update");
    registry
        .record_region_health(
            secondary_region.clone(),
            RegionHealthStatus::Healthy,
            baseline + Duration::from_secs(1),
        )
        .expect("secondary health update");
    registry
        .disseminate_to_node(node.clone(), baseline + Duration::from_secs(2))
        .expect("baseline dissemination");

    let baseline_regions = registry
        .routing_regions_for_node(&node, baseline + Duration::from_secs(2))
        .expect("baseline routing view");
    let baseline_decision = strategy.choose_region(&baseline_regions, BrownoutMode::Disabled);
    assert_eq!(
        baseline_decision.selected_region_id,
        Some(primary_region.clone())
    );
    assert_eq!(
        baseline_decision.reason_code,
        RoutingReasonCode::WeightedPrimary
    );

    registry
        .record_region_health(
            primary_region.clone(),
            RegionHealthStatus::Unhealthy,
            baseline + Duration::from_secs(3),
        )
        .expect("evacuation update");
    registry
        .disseminate_to_node(node.clone(), baseline + Duration::from_secs(4))
        .expect("evacuation dissemination");

    let evacuation_regions = registry
        .routing_regions_for_node(&node, baseline + Duration::from_secs(4))
        .expect("evacuation routing view");
    let evacuation_decision = strategy.choose_region(&evacuation_regions, BrownoutMode::Disabled);
    assert_eq!(
        evacuation_decision.selected_region_id,
        Some(secondary_region.clone()),
        "traffic must evacuate away from unhealthy primary"
    );
    assert_eq!(
        evacuation_decision.reason_code,
        RoutingReasonCode::FailoverTierEscalation
    );

    strategy.set_route_policy(
        secondary_region.clone(),
        WeightedRoutePolicy::new(FailoverTier::new(1).expect("tier"), 100).expect("policy"),
    );
    let cutover_decision = strategy.choose_region(&evacuation_regions, BrownoutMode::Disabled);
    assert_eq!(
        cutover_decision.selected_region_id,
        Some(secondary_region.clone()),
        "cutover keeps traffic on designated active region"
    );
    assert_eq!(
        cutover_decision.reason_code,
        RoutingReasonCode::WeightedPrimary
    );

    strategy.set_route_policy(
        secondary_region.clone(),
        WeightedRoutePolicy::new(FailoverTier::new(2).expect("tier"), 70).expect("policy"),
    );
    registry
        .record_region_health(
            primary_region.clone(),
            RegionHealthStatus::Healthy,
            baseline + Duration::from_secs(5),
        )
        .expect("rejoin update");
    registry
        .disseminate_to_node(node.clone(), baseline + Duration::from_secs(6))
        .expect("rejoin dissemination");

    let rejoin_regions = registry
        .routing_regions_for_node(&node, baseline + Duration::from_secs(6))
        .expect("rejoin routing view");
    let rejoin_decision = strategy.choose_region(&rejoin_regions, BrownoutMode::Disabled);
    assert_eq!(
        rejoin_decision.selected_region_id,
        Some(primary_region),
        "primary should rejoin after health recovery"
    );
    assert_eq!(
        rejoin_decision.reason_code,
        RoutingReasonCode::WeightedPrimary
    );
}

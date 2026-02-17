use grip::domain::region_registry::{
    RegionHealthStatus, RegionId, RegionRegistry, RegionRegistryError, RegionRegistryThresholds,
    RoutingNodeId, DEFAULT_HEALTH_PROPAGATION_P99_BUDGET, DEFAULT_STALE_HEALTH_CUTOFF,
};
use std::time::{Duration, SystemTime};

#[test]
fn dissemination_tracks_p99_latency_and_budget_breach() {
    let mut registry = RegionRegistry::default();
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(500_000);
    let node = RoutingNodeId::new("router-a").expect("node id");
    let region_1 = RegionId::new("us-east-1").expect("region id");
    let region_2 = RegionId::new("eu-west-1").expect("region id");

    registry
        .record_region_health(region_1, RegionHealthStatus::Healthy, now)
        .expect("region 1 update should record");
    registry
        .disseminate_to_node(node.clone(), now + Duration::from_secs(3))
        .expect("first dissemination should succeed");

    registry
        .record_region_health(
            region_2,
            RegionHealthStatus::Degraded,
            now + Duration::from_secs(1),
        )
        .expect("region 2 update should record");
    registry
        .disseminate_to_node(node, now + Duration::from_secs(9))
        .expect("second dissemination should succeed");

    assert_eq!(
        registry.propagation_p99(),
        Some(Duration::from_secs(8)),
        "p99 should track worst propagated sample in this dataset"
    );
    assert!(
        !registry.is_propagation_within_budget(),
        "p99 greater than 5s should breach dissemination budget"
    );
}

#[test]
fn stale_health_is_excluded_from_primary_routing_set() {
    let mut registry = RegionRegistry::default();
    let baseline = SystemTime::UNIX_EPOCH + Duration::from_secs(600_000);
    let node = RoutingNodeId::new("router-b").expect("node id");
    let stale_region = RegionId::new("ap-south-1").expect("region id");
    let fresh_region = RegionId::new("us-west-2").expect("region id");

    registry
        .record_region_health(stale_region.clone(), RegionHealthStatus::Healthy, baseline)
        .expect("stale region update should record");
    registry
        .record_region_health(
            fresh_region.clone(),
            RegionHealthStatus::Healthy,
            baseline + Duration::from_secs(2),
        )
        .expect("fresh region update should record");
    registry
        .disseminate_to_node(node.clone(), baseline + Duration::from_secs(2))
        .expect("dissemination should succeed");

    let routing = registry
        .routing_regions_for_node(&node, baseline + Duration::from_secs(16))
        .expect("routing query should succeed");
    assert_eq!(routing.len(), 1, "stale entries must be removed");
    assert_eq!(routing[0].region_id, fresh_region);
    assert!(routing[0].age <= DEFAULT_STALE_HEALTH_CUTOFF);
}

#[test]
fn dissemination_channel_delivers_updates_to_each_node_independently() {
    let mut registry = RegionRegistry::default();
    let baseline = SystemTime::UNIX_EPOCH + Duration::from_secs(700_000);
    let region = RegionId::new("us-central-1").expect("region id");
    let node_a = RoutingNodeId::new("router-c").expect("node id");
    let node_b = RoutingNodeId::new("router-d").expect("node id");

    registry
        .record_region_health(region.clone(), RegionHealthStatus::Healthy, baseline)
        .expect("first update should record");
    registry
        .record_region_health(
            region.clone(),
            RegionHealthStatus::Unhealthy,
            baseline + Duration::from_secs(1),
        )
        .expect("second update should record");

    let delivered_a = registry
        .disseminate_to_node(node_a.clone(), baseline + Duration::from_secs(2))
        .expect("node a dissemination should succeed");
    let delivered_b = registry
        .disseminate_to_node(node_b.clone(), baseline + Duration::from_secs(3))
        .expect("node b dissemination should succeed");
    assert_eq!(delivered_a, 2);
    assert_eq!(delivered_b, 2);

    let node_a_view = registry
        .routing_regions_for_node(&node_a, baseline + Duration::from_secs(3))
        .expect("node a routing query");
    let node_b_view = registry
        .routing_regions_for_node(&node_b, baseline + Duration::from_secs(3))
        .expect("node b routing query");
    assert_eq!(node_a_view.len(), 1);
    assert_eq!(node_b_view.len(), 1);
    assert_eq!(node_a_view[0].status, RegionHealthStatus::Unhealthy);
    assert_eq!(node_b_view[0].status, RegionHealthStatus::Unhealthy);
}

#[test]
fn registry_validates_thresholds_ids_and_time_skew() {
    assert!(matches!(
        RegionRegistryThresholds::new(Duration::ZERO, Duration::from_secs(15)),
        Err(RegionRegistryError::InvalidPropagationBudget)
    ));
    assert!(matches!(
        RegionRegistryThresholds::new(Duration::from_secs(5), Duration::ZERO),
        Err(RegionRegistryError::InvalidStaleHealthCutoff)
    ));
    assert!(matches!(
        RegionId::new("  "),
        Err(RegionRegistryError::InvalidRegionId)
    ));
    assert!(matches!(
        RoutingNodeId::new(""),
        Err(RegionRegistryError::InvalidRoutingNodeId)
    ));

    let thresholds = RegionRegistryThresholds::new(
        DEFAULT_HEALTH_PROPAGATION_P99_BUDGET,
        DEFAULT_STALE_HEALTH_CUTOFF,
    )
    .expect("thresholds should be valid");
    let mut registry = RegionRegistry::new(thresholds).expect("registry should initialize");
    let node = RoutingNodeId::new("router-time-skew").expect("node id");
    let region = RegionId::new("sa-east-1").expect("region id");
    let observed_at = SystemTime::UNIX_EPOCH + Duration::from_secs(800_010);
    registry
        .record_region_health(region, RegionHealthStatus::Healthy, observed_at)
        .expect("update should record");

    let skew =
        registry.disseminate_to_node(node, SystemTime::UNIX_EPOCH + Duration::from_secs(800_000));
    assert!(matches!(skew, Err(RegionRegistryError::TimeSkew)));
}

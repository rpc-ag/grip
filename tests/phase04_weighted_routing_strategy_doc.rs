use std::fs;

#[test]
fn phase04_weighted_routing_doc_covers_failover_and_brownout_contract() {
    let doc = fs::read_to_string("docs/phase04-weighted-routing-strategy.md")
        .expect("phase04 weighted routing strategy doc should exist");

    assert!(doc.contains("# Phase 04 Weighted Routing Strategy"));
    assert!(doc.contains("failover tier"));
    assert!(doc.contains("BrownoutMode"));
    assert!(doc.contains("degraded regions are penalized"));
    assert!(doc.contains("stale entries older than cutoff (`15s`) are excluded"));
    assert!(doc.contains("src/domain/weighted_routing.rs"));
    assert!(doc.contains("WeightedRoutingStrategy"));
    assert!(doc.contains("RoutingReasonCode"));
    assert!(doc.contains(
        "cargo test --test phase04_weighted_routing_strategy --test phase04_weighted_routing_strategy_doc -- --test-threads=1"
    ));
}

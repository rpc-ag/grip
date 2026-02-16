use std::fs;

#[test]
fn phase04_region_registry_doc_covers_p99_and_stale_cutoff_contract() {
    let doc = fs::read_to_string("docs/phase04-region-registry-health-dissemination.md")
        .expect("phase04 region registry doc should exist");

    assert!(doc.contains("# Phase 04 Region Registry and Health Dissemination"));
    assert!(doc.contains("Propagation p99 budget: `<= 5s`."));
    assert!(doc.contains("Stale-health cutoff: `15s`."));
    assert!(doc.contains("excluded from the primary routing set"));
    assert!(doc.contains("src/domain/region_registry.rs"));
    assert!(doc.contains("RegionRegistry"));
    assert!(doc.contains("RegionHealthUpdate"));
    assert!(doc.contains("disseminate_to_node"));
    assert!(doc.contains("propagation_p99"));
    assert!(doc.contains("routing_regions_for_node"));
    assert!(doc.contains(
        "cargo test --test phase04_region_registry_health_dissemination --test phase04_region_registry_health_dissemination_doc -- --test-threads=1"
    ));
}

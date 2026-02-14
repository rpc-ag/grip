use std::fs;

#[test]
fn introspection_metrics_schema_exporter_doc_covers_snapshot_and_staging_validation() {
    let doc = fs::read_to_string("docs/introspection-metrics-schema-exporter.md")
        .expect("introspection metrics schema/exporter doc should exist");

    assert!(doc.contains("# Introspection Metrics Schema/Exporter (Phase 03)"));
    assert!(doc.contains("src/metrics/schema.rs"));
    assert!(doc.contains("METRIC_DESCRIPTORS"));
    assert!(doc.contains("`/metrics`"));
    assert!(doc.contains("text/plain; version=0.0.4"));
    assert!(doc.contains("grip_decode_success_total"));
    assert!(doc.contains("grip_decode_error_malformed_total"));
    assert!(doc.contains("grip_decode_error_unsupported_version_total"));
    assert!(doc.contains("grip_decode_error_limit_exceeded_total"));
    assert!(doc.contains("grip_decode_error_internal_total"));
    assert!(doc.contains("grip_observability_schema_version"));
    assert!(doc.contains("metrics_schema_snapshot_matches_centralized_descriptor_contract"));
    assert!(doc.contains("metrics_emitters_record_decode_success_and_classed_errors"));
    assert!(doc.contains("old_dashboards_keep_working_with_existing_metric_queries"));
    assert!(doc.contains("new_dashboards_can_read_observability_schema_version"));
    assert!(doc.contains("treat a missing `grip_observability_schema_version` metric as schema"));
    assert!(doc.contains("staging"));
    assert!(doc.contains("curl -s http://<staging-edge-host>:8787/metrics"));
}

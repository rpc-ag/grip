use grip::metrics::schema::METRIC_DESCRIPTORS;
use std::fs;

#[test]
fn phase03_telemetry_schema_doc_covers_metric_names_labels_cardinality_and_review_record() {
    let doc = fs::read_to_string("docs/phase03-telemetry-schema.md")
        .expect("phase03 telemetry schema doc should exist");
    let review = fs::read_to_string("docs/reviews/phase03-telemetry-schema-review.md")
        .expect("phase03 telemetry schema review record should exist");

    assert!(doc.contains("# Phase 03 Telemetry Schema"));
    assert!(doc.contains("src/metrics/schema.rs"));
    assert!(doc.contains("grip_observability_schema_version"));
    assert!(doc.contains("## Metric names"));
    assert!(doc.contains("## Label policy"));
    assert!(doc.contains("## Cardinality rules"));

    for descriptor in METRIC_DESCRIPTORS {
        assert!(
            doc.contains(descriptor.name),
            "telemetry schema doc should include metric name {}",
            descriptor.name
        );
    }

    assert!(doc.contains("session_id"));
    assert!(doc.contains("stream_id"));
    assert!(doc.contains("request_id"));
    assert!(doc.contains("trace_id"));
    assert!(doc.contains("correlation_id"));
    assert!(doc.contains("workspace_id"));
    assert!(doc.contains("unbounded free-form string"));
    assert!(doc.contains("platform + ops approval"));
    assert!(doc.contains("docs/reviews/phase03-telemetry-schema-review.md"));

    assert!(review.contains("# Phase 03 Telemetry Schema Review Record"));
    assert!(review.contains("Date: 2026-02-16"));
    assert!(review.contains("## Platform review"));
    assert!(review.contains("Status: approved"));
    assert!(review.contains("## Ops review"));
    assert!(review.contains("Status: approved"));
}

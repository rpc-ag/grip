use std::fs;

#[test]
fn phase04_observability_instrumentation_closure_doc_covers_items_21_24_and_runner() {
    let doc = fs::read_to_string("docs/phase04-observability-instrumentation-closure.md")
        .expect("phase04 observability + instrumentation closure doc should exist");

    assert!(doc.contains("# Phase 04 Observability + Instrumentation DoD Closure"));
    assert!(doc.contains("`21`"));
    assert!(doc.contains("`24`"));
    assert!(doc.contains("src/metrics/label_policy.rs"));
    assert!(doc.contains("src/metrics/schema.rs"));
    assert!(doc.contains("docs/phase03-telemetry-schema.md"));
    assert!(doc.contains("docs/phase03-metrics-label-policy.md"));
    assert!(doc.contains("src/runtime/task.rs"));
    assert!(doc.contains("docs/spawn-instrumentation.md"));
    assert!(doc.contains("phase03_metric_label_policy"));
    assert!(doc.contains("phase03_telemetry_schema_doc"));
    assert!(doc.contains("spawn_instrumentation"));
    assert!(doc.contains("scripts/phase04-observability-instrumentation-check.sh"));
}

use std::fs;

#[test]
fn phase03_metrics_label_policy_and_latency_docs_cover_contracts() {
    let label_policy = fs::read_to_string("docs/phase03-metrics-label-policy.md")
        .expect("phase03 metrics label policy doc should exist");
    let latency = fs::read_to_string("docs/phase03-latency-attribution.md")
        .expect("phase03 latency attribution doc should exist");

    assert!(label_policy.contains("# Phase 03 Metrics Label Policy"));
    assert!(label_policy.contains("src/metrics/label_policy.rs"));
    assert!(label_policy.contains("MetricLabelSet"));
    assert!(label_policy.contains("metric_label_set!"));
    assert!(label_policy.contains("Allowlisted keys"));
    assert!(label_policy.contains("Forbidden label classes"));
    assert!(label_policy.contains("session_id"));
    assert!(label_policy.contains("request_id"));
    assert!(label_policy.contains("trace_id"));
    assert!(label_policy.contains("correlation_id"));
    assert!(label_policy.contains("MAX_ALLOWLISTED_LABELS_PER_METRIC"));
    assert!(label_policy.contains("cargo test --test phase03_metric_label_policy"));

    assert!(latency.contains("# Phase 03 Latency Attribution Model"));
    assert!(latency.contains("src/metrics/latency_attribution.rs"));
    assert!(latency.contains("LatencyAttributionSample"));
    assert!(latency.contains("LatencyAttributionPipeline"));
    assert!(latency.contains("grip_introspection_latency_attribution_ms"));
    assert!(latency.contains("grip_introspection_latency_attribution_p99_ms"));
    assert!(latency.contains("queue + process + io + persistence + backoff == total"));
    assert!(latency.contains("p99 triage workflow"));
    assert!(latency.contains("phase03-latency-attribution-report.md"));
    assert!(latency.contains("cargo test --test phase03_latency_attribution"));
}

use grip::metric_label_set;
use grip::metrics::label_policy::{
    is_forbidden_dynamic_label_key, parse_external_label, ComponentLabel, DecodeErrorClassLabel,
    MetricLabel, MetricLabelPolicyError, MetricLabelSet, MetricLabelValue, RuntimeStateLabel,
    TransportKindLabel,
};

#[test]
fn metric_label_policy_accepts_only_allowlisted_keys_and_values() {
    let transport = parse_external_label("transport_kind", "quic").expect("allowlisted key/value");
    assert_eq!(
        transport,
        MetricLabel::new(MetricLabelValue::TransportKind(TransportKindLabel::Quic))
    );

    let decode_error =
        parse_external_label("decode_error_class", "limit_exceeded").expect("allowlisted value");
    assert_eq!(
        decode_error,
        MetricLabel::new(MetricLabelValue::DecodeErrorClass(
            DecodeErrorClassLabel::LimitExceeded,
        ))
    );

    let mut labels = MetricLabelSet::new();
    labels
        .insert(MetricLabel::new(MetricLabelValue::Component(
            ComponentLabel::Introspection,
        )))
        .expect("insert component");
    labels
        .insert(MetricLabel::new(MetricLabelValue::State(
            RuntimeStateLabel::Degraded,
        )))
        .expect("insert state");
    assert_eq!(
        labels.render_prometheus_fragment(),
        "{component=\"introspection\",state=\"degraded\"}"
    );
}

#[test]
fn metric_label_policy_blocks_dynamic_unknown_and_duplicate_labels() {
    assert!(is_forbidden_dynamic_label_key("session_id"));
    assert!(is_forbidden_dynamic_label_key("request_id"));
    assert!(is_forbidden_dynamic_label_key("trace_id"));
    assert!(is_forbidden_dynamic_label_key("correlation_id"));
    assert!(is_forbidden_dynamic_label_key("workspace_id"));

    let forbidden = parse_external_label("session_id", "s-123").expect_err("must reject key");
    assert!(matches!(
        forbidden,
        MetricLabelPolicyError::ForbiddenDynamicLabelKey { .. }
    ));

    let forbidden = parse_external_label("trace_id", "trace-123").expect_err("must reject key");
    assert!(matches!(
        forbidden,
        MetricLabelPolicyError::ForbiddenDynamicLabelKey { .. }
    ));

    let unknown = parse_external_label("cluster_name", "use1").expect_err("must reject key");
    assert!(matches!(
        unknown,
        MetricLabelPolicyError::UnknownLabelKey { .. }
    ));

    let invalid_value =
        parse_external_label("transport_kind", "tcp").expect_err("must reject value");
    assert!(matches!(
        invalid_value,
        MetricLabelPolicyError::InvalidLabelValue { .. }
    ));

    let duplicate = metric_label_set!(
        MetricLabelValue::State(RuntimeStateLabel::Healthy),
        MetricLabelValue::State(RuntimeStateLabel::Degraded),
    )
    .expect_err("duplicate keys should fail");
    assert!(matches!(
        duplicate,
        MetricLabelPolicyError::DuplicateLabelKey { .. }
    ));
}

use grip::runtime::isolation_pool::{
    evaluate_isolation_pool_saturation, IsolationPoolError, IsolationPoolKind, IsolationPoolLevel,
    IsolationPoolSaturationConfig, IsolationPoolTelemetry,
};

#[test]
fn saturation_detection_covers_all_isolation_pools_with_overload_signals() {
    let telemetry = [
        IsolationPoolTelemetry::new(IsolationPoolKind::Io, 92, 0, 100, 10)
            .expect("valid io telemetry"),
        IsolationPoolTelemetry::new(IsolationPoolKind::Blocking, 40, 2, 100, 10)
            .expect("valid blocking telemetry"),
        IsolationPoolTelemetry::new(IsolationPoolKind::Introspection, 96, 0, 100, 10)
            .expect("valid introspection telemetry"),
        IsolationPoolTelemetry::new(IsolationPoolKind::PluginPolicy, 15, 10, 100, 10)
            .expect("valid plugin/policy telemetry"),
    ];

    let signals =
        evaluate_isolation_pool_saturation(&telemetry, IsolationPoolSaturationConfig::default())
            .expect("default config should be valid");

    assert_eq!(signals.len(), 4);
    assert_eq!(signals[0].kind, IsolationPoolKind::Io);
    assert_eq!(signals[0].level, IsolationPoolLevel::Warning);
    assert_eq!(signals[1].kind, IsolationPoolKind::Blocking);
    assert_eq!(signals[1].level, IsolationPoolLevel::Healthy);
    assert_eq!(signals[2].kind, IsolationPoolKind::Introspection);
    assert_eq!(signals[2].level, IsolationPoolLevel::Overloaded);
    assert_eq!(signals[3].kind, IsolationPoolKind::PluginPolicy);
    assert_eq!(signals[3].level, IsolationPoolLevel::Overloaded);

    assert_eq!(
        signals[2].overload_signal_code(),
        Some("grip::runtime::pool_introspection_overloaded")
    );
    assert_eq!(
        signals[3].overload_signal_code(),
        Some("grip::runtime::pool_plugin_policy_overloaded")
    );
}

#[test]
fn saturation_detection_uses_queue_pressure_for_warning_level() {
    let telemetry = [
        IsolationPoolTelemetry::new(IsolationPoolKind::Blocking, 20, 19, 100, 20)
            .expect("valid telemetry"),
    ];

    let signals =
        evaluate_isolation_pool_saturation(&telemetry, IsolationPoolSaturationConfig::default())
            .expect("default config should be valid");
    assert_eq!(signals.len(), 1);
    assert_eq!(signals[0].kind, IsolationPoolKind::Blocking);
    assert_eq!(signals[0].utilization_bps, 9500);
    assert_eq!(signals[0].level, IsolationPoolLevel::Warning);
}

#[test]
fn saturation_detection_rejects_invalid_threshold_ordering() {
    let telemetry = [
        IsolationPoolTelemetry::new(IsolationPoolKind::Io, 90, 0, 100, 10)
            .expect("valid telemetry"),
    ];
    let err = evaluate_isolation_pool_saturation(
        &telemetry,
        IsolationPoolSaturationConfig {
            warning_bps: 9800,
            overload_bps: 9800,
        },
    )
    .expect_err("overload threshold must be above warning threshold");
    assert_eq!(err, IsolationPoolError::InvalidThresholdOrdering);
}

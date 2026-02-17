use grip::runtime::isolation_pool::{
    IsolationPoolError, IsolationPoolKind, IsolationPoolLevel, IsolationPoolSaturationConfig,
    IsolationPoolSet, IsolationPoolTelemetry,
};

fn sample(
    kind: IsolationPoolKind,
    active_tasks: u32,
    queued_tasks: u32,
    active_capacity: u32,
    queue_capacity: u32,
) -> IsolationPoolTelemetry {
    IsolationPoolTelemetry::new(
        kind,
        active_tasks,
        queued_tasks,
        active_capacity,
        queue_capacity,
    )
    .expect("telemetry should be valid")
}

#[test]
fn pool_set_requires_all_isolation_pool_kinds() {
    let set =
        IsolationPoolSet::new(IsolationPoolSaturationConfig::default()).expect("valid config");
    let telemetry = [
        sample(IsolationPoolKind::Io, 10, 0, 100, 10),
        sample(IsolationPoolKind::Blocking, 10, 0, 100, 10),
        sample(IsolationPoolKind::Introspection, 10, 0, 100, 10),
    ];

    let err = set
        .evaluate(&telemetry)
        .expect_err("missing plugin/policy pool should fail");
    assert_eq!(
        err,
        IsolationPoolError::MissingKind {
            kind: IsolationPoolKind::PluginPolicy
        }
    );
}

#[test]
fn pool_set_rejects_duplicate_pool_kinds() {
    let set =
        IsolationPoolSet::new(IsolationPoolSaturationConfig::default()).expect("valid config");
    let telemetry = [
        sample(IsolationPoolKind::Io, 10, 0, 100, 10),
        sample(IsolationPoolKind::Blocking, 10, 0, 100, 10),
        sample(IsolationPoolKind::Introspection, 10, 0, 100, 10),
        sample(IsolationPoolKind::Io, 20, 0, 100, 10),
    ];

    let err = set
        .evaluate(&telemetry)
        .expect_err("duplicate io pool should fail");
    assert_eq!(
        err,
        IsolationPoolError::DuplicateKind {
            kind: IsolationPoolKind::Io
        }
    );
}

#[test]
fn pool_set_reports_warning_and_overload_counts() {
    let set =
        IsolationPoolSet::new(IsolationPoolSaturationConfig::default()).expect("valid config");
    let telemetry = [
        sample(IsolationPoolKind::Io, 91, 0, 100, 10),
        sample(IsolationPoolKind::Blocking, 45, 0, 100, 10),
        sample(IsolationPoolKind::Introspection, 96, 0, 100, 10),
        sample(IsolationPoolKind::PluginPolicy, 20, 10, 100, 10),
    ];

    let report = set
        .evaluate(&telemetry)
        .expect("valid pool set should evaluate");
    assert_eq!(report.warning_count, 1);
    assert_eq!(report.overload_count, 2);
    assert_eq!(report.signals.len(), 4);

    let introspection = report
        .signals
        .iter()
        .find(|signal| signal.kind == IsolationPoolKind::Introspection)
        .expect("introspection signal should be present");
    assert_eq!(introspection.level, IsolationPoolLevel::Overloaded);
    assert_eq!(
        introspection.overload_signal_code(),
        Some("grip::runtime::pool_introspection_overloaded")
    );
}

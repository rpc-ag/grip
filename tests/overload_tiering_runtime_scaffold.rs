use grip::runtime::actor::WorkerKind;
use grip::runtime::overload::{
    action_for_boundary, classify_boundary, OverloadAction, OverloadBoundary, OverloadClass,
};

#[test]
fn overload_boundary_classification_and_actions_match_phase01_contract() {
    assert_eq!(
        classify_boundary(OverloadBoundary::ControlPlaneMailbox(
            WorkerKind::ConnSupervisor
        )),
        OverloadClass::ControlPlane
    );
    assert_eq!(
        action_for_boundary(OverloadBoundary::ControlPlaneMailbox(
            WorkerKind::ConnSupervisor
        )),
        OverloadAction::Reject
    );

    assert_eq!(
        classify_boundary(OverloadBoundary::DataPlaneIngress),
        OverloadClass::DataPlane
    );
    assert_eq!(
        action_for_boundary(OverloadBoundary::DataPlaneIngress),
        OverloadAction::Backpressure
    );

    assert_eq!(
        classify_boundary(OverloadBoundary::TelemetryExport),
        OverloadClass::Telemetry
    );
    assert_eq!(
        action_for_boundary(OverloadBoundary::TelemetryExport),
        OverloadAction::Shed
    );

    assert_eq!(
        classify_boundary(OverloadBoundary::IntrospectionQueue),
        OverloadClass::Introspection
    );
    assert_eq!(
        action_for_boundary(OverloadBoundary::IntrospectionQueue),
        OverloadAction::Degrade
    );

    assert_eq!(
        classify_boundary(OverloadBoundary::ReplayWindow),
        OverloadClass::Replay
    );
    assert_eq!(
        action_for_boundary(OverloadBoundary::ReplayWindow),
        OverloadAction::SuspendProducer
    );
}

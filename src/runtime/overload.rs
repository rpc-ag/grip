use crate::runtime::actor::WorkerKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverloadClass {
    ControlPlane,
    DataPlane,
    Telemetry,
    Introspection,
    Replay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverloadAction {
    Reject,
    Backpressure,
    Shed,
    Degrade,
    SuspendProducer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverloadBoundary {
    ControlPlaneMailbox(WorkerKind),
    DataPlaneIngress,
    TelemetryExport,
    IntrospectionQueue,
    ReplayWindow,
}

pub fn classify_boundary(boundary: OverloadBoundary) -> OverloadClass {
    match boundary {
        OverloadBoundary::ControlPlaneMailbox(_) => OverloadClass::ControlPlane,
        OverloadBoundary::DataPlaneIngress => OverloadClass::DataPlane,
        OverloadBoundary::TelemetryExport => OverloadClass::Telemetry,
        OverloadBoundary::IntrospectionQueue => OverloadClass::Introspection,
        OverloadBoundary::ReplayWindow => OverloadClass::Replay,
    }
}

pub fn action_for_class(class: OverloadClass) -> OverloadAction {
    match class {
        OverloadClass::ControlPlane => OverloadAction::Reject,
        OverloadClass::DataPlane => OverloadAction::Backpressure,
        OverloadClass::Telemetry => OverloadAction::Shed,
        OverloadClass::Introspection => OverloadAction::Degrade,
        OverloadClass::Replay => OverloadAction::SuspendProducer,
    }
}

pub fn action_for_boundary(boundary: OverloadBoundary) -> OverloadAction {
    action_for_class(classify_boundary(boundary))
}

#[cfg(test)]
mod tests {
    use super::{
        action_for_boundary, classify_boundary, OverloadAction, OverloadBoundary, OverloadClass,
    };
    use crate::runtime::actor::WorkerKind;

    #[test]
    fn classify_boundary_maps_every_boundary_to_expected_class() {
        assert_eq!(
            classify_boundary(OverloadBoundary::ControlPlaneMailbox(
                WorkerKind::ConnSupervisor
            )),
            OverloadClass::ControlPlane
        );
        assert_eq!(
            classify_boundary(OverloadBoundary::DataPlaneIngress),
            OverloadClass::DataPlane
        );
        assert_eq!(
            classify_boundary(OverloadBoundary::TelemetryExport),
            OverloadClass::Telemetry
        );
        assert_eq!(
            classify_boundary(OverloadBoundary::IntrospectionQueue),
            OverloadClass::Introspection
        );
        assert_eq!(
            classify_boundary(OverloadBoundary::ReplayWindow),
            OverloadClass::Replay
        );
    }

    #[test]
    fn action_for_boundary_routes_to_expected_policy() {
        assert_eq!(
            action_for_boundary(OverloadBoundary::ControlPlaneMailbox(
                WorkerKind::PersistenceWorker
            )),
            OverloadAction::Reject
        );
        assert_eq!(
            action_for_boundary(OverloadBoundary::DataPlaneIngress),
            OverloadAction::Backpressure
        );
        assert_eq!(
            action_for_boundary(OverloadBoundary::TelemetryExport),
            OverloadAction::Shed
        );
        assert_eq!(
            action_for_boundary(OverloadBoundary::IntrospectionQueue),
            OverloadAction::Degrade
        );
        assert_eq!(
            action_for_boundary(OverloadBoundary::ReplayWindow),
            OverloadAction::SuspendProducer
        );
    }
}

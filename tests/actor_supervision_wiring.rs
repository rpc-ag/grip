use grip::runtime::actor::WorkerKind;
use grip::runtime::supervision::{
    decision_for_worker_failure, strategy_for_worker, SupervisionDecision, SupervisionStrategy,
};

#[test]
fn worker_supervision_strategy_map_matches_phase01_contract() {
    assert_eq!(
        strategy_for_worker(WorkerKind::ConnSupervisor),
        SupervisionStrategy::Escalate
    );
    assert!(matches!(
        strategy_for_worker(WorkerKind::StreamRegistry),
        SupervisionStrategy::RestartWithBackoff { .. }
    ));
    assert!(matches!(
        strategy_for_worker(WorkerKind::PersistenceWorker),
        SupervisionStrategy::RestartWithBackoff { .. }
    ));
    assert!(matches!(
        strategy_for_worker(WorkerKind::IntrospectionWorker),
        SupervisionStrategy::RestartWithBackoff { .. }
    ));
}

#[test]
fn worker_failure_decisions_route_to_expected_actions() {
    let conn = decision_for_worker_failure(WorkerKind::ConnSupervisor, 1)
        .expect("conn supervision decision should resolve");
    assert_eq!(conn, SupervisionDecision::Escalate { attempt: 1 });

    let stream = decision_for_worker_failure(WorkerKind::StreamRegistry, 1)
        .expect("stream supervision decision should resolve");
    assert!(matches!(
        stream,
        SupervisionDecision::RestartAfter { attempt: 1, .. }
    ));

    let stream_escalated = decision_for_worker_failure(WorkerKind::StreamRegistry, 10)
        .expect("stream escalation decision should resolve");
    assert!(matches!(
        stream_escalated,
        SupervisionDecision::Escalate { .. }
    ));
}

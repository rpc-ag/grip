use grip::runtime::actor_graph::{ActorGraphSupervisor, ActorRuntimeEvent, WorkerKind};
use grip::runtime::budget::ResourceBudgetConfig;
use tokio::sync::mpsc;

#[tokio::test(flavor = "current_thread")]
async fn budget_derived_capacities_boot_actor_graph_and_shutdown_gracefully() {
    let capacities = ResourceBudgetConfig {
        max_sessions: 128,
        max_streams_per_session: 16,
        memory_budget_bytes: 64 * 1024 * 1024,
        fd_budget: 2048,
        queue_memory_fraction_bps: 2500,
    }
    .derive_actor_mailbox_capacities()
    .expect("resource budget should derive actor capacities");

    let (event_tx, mut event_rx) = mpsc::unbounded_channel();
    let supervisor = ActorGraphSupervisor::start_with_capacities(event_tx, capacities)
        .await
        .expect("supervisor should start from budget-derived capacities");

    for worker in WorkerKind::STARTUP_ORDER {
        supervisor
            .try_send_control(worker)
            .expect("probe should fit in running mailbox");
    }

    let mut started = Vec::new();
    for _ in 0..WorkerKind::STARTUP_ORDER.len() {
        let event = event_rx.recv().await.expect("startup event");
        if let ActorRuntimeEvent::WorkerStarted(kind) = event {
            started.push(kind);
        }
    }
    assert_eq!(started, WorkerKind::STARTUP_ORDER);

    supervisor
        .shutdown()
        .await
        .expect("shutdown should remain graceful");
}

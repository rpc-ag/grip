use grip::runtime::actor_graph::{ActorGraphSupervisor, ActorRuntimeEvent, WorkerKind};
use tokio::sync::mpsc;

#[tokio::test(flavor = "current_thread")]
async fn actor_graph_starts_workers_in_order_and_shuts_down_gracefully() {
    let (event_tx, mut event_rx) = mpsc::unbounded_channel();
    let supervisor = ActorGraphSupervisor::start(event_tx)
        .await
        .expect("startup should succeed");

    let mut started = Vec::new();
    for _ in 0..WorkerKind::STARTUP_ORDER.len() {
        let event = event_rx
            .recv()
            .await
            .expect("startup event should be emitted");
        match event {
            ActorRuntimeEvent::WorkerStarted(kind) => started.push(kind),
            other => panic!("unexpected event before startup completed: {other:?}"),
        }
    }
    assert_eq!(started, WorkerKind::STARTUP_ORDER);

    supervisor
        .shutdown()
        .await
        .expect("graceful shutdown should succeed");

    let mut stopped = Vec::new();
    for _ in 0..WorkerKind::STARTUP_ORDER.len() {
        let event = event_rx
            .recv()
            .await
            .expect("shutdown event should be emitted");
        match event {
            ActorRuntimeEvent::WorkerStopped(kind) => stopped.push(kind),
            other => panic!("unexpected event during shutdown: {other:?}"),
        }
    }

    stopped.sort();
    let mut expected = WorkerKind::STARTUP_ORDER.to_vec();
    expected.sort();
    assert_eq!(stopped, expected);
}

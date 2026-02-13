use grip::error::RuntimeError;
use grip::runtime::actor_graph::{
    ActorGraphOptions, ActorGraphSupervisor, ActorMailboxCapacities, ActorRuntimeEvent,
    ShutdownMode, ShutdownSummary, WorkerKind,
};
use tokio::sync::mpsc;
use tokio::time::Duration;

async fn consume_startup_events(event_rx: &mut mpsc::UnboundedReceiver<ActorRuntimeEvent>) {
    for _ in 0..WorkerKind::STARTUP_ORDER.len() {
        let event = event_rx
            .recv()
            .await
            .expect("startup event should be emitted");
        match event {
            ActorRuntimeEvent::WorkerStarted(_) => {}
            other => panic!("unexpected event before startup completed: {other:?}"),
        }
    }
}

#[tokio::test(flavor = "current_thread")]
async fn shutdown_coordinator_reports_graceful_summary() {
    let (event_tx, mut event_rx) = mpsc::unbounded_channel();
    let supervisor = ActorGraphSupervisor::start(event_tx)
        .await
        .expect("startup should succeed");
    consume_startup_events(&mut event_rx).await;

    supervisor
        .shutdown()
        .await
        .expect("graceful shutdown should succeed");

    let mut stopped = Vec::new();
    let mut summary: Option<ShutdownSummary> = None;
    for _ in 0..=WorkerKind::STARTUP_ORDER.len() {
        let event = event_rx
            .recv()
            .await
            .expect("shutdown event should be emitted");
        match event {
            ActorRuntimeEvent::WorkerStopped(kind) => stopped.push(kind),
            ActorRuntimeEvent::ShutdownSummary(payload) => summary = Some(payload),
            other => panic!("unexpected event during shutdown: {other:?}"),
        }
    }

    assert_eq!(stopped.len(), WorkerKind::STARTUP_ORDER.len());
    let summary = summary.expect("shutdown summary should be emitted");
    assert_eq!(summary.mode, ShutdownMode::Graceful);
    assert_eq!(summary.requested_workers, WorkerKind::STARTUP_ORDER.len());
    assert_eq!(summary.stopped_workers, WorkerKind::STARTUP_ORDER.len());
    assert!(summary.timed_out_workers.is_empty());
}

#[tokio::test(flavor = "current_thread")]
async fn shutdown_coordinator_returns_timeout_for_stuck_worker() {
    let (event_tx, mut event_rx) = mpsc::unbounded_channel();
    let options = ActorGraphOptions {
        shutdown_grace_period: Duration::from_millis(200),
        ignore_shutdown_workers: vec![WorkerKind::StreamRegistry],
    };
    let supervisor = ActorGraphSupervisor::start_with_options(
        event_tx,
        ActorMailboxCapacities::default(),
        options,
    )
    .await
    .expect("startup should succeed");
    consume_startup_events(&mut event_rx).await;

    let err = supervisor
        .shutdown()
        .await
        .expect_err("shutdown should time out when a worker ignores cancellation");

    match err {
        RuntimeError::ShutdownTimeout {
            deadline_ms,
            timed_out_workers,
        } => {
            assert_eq!(deadline_ms, 200);
            assert_eq!(timed_out_workers, vec![WorkerKind::StreamRegistry]);
        }
        other => panic!("expected shutdown timeout error, got {other:?}"),
    }

    let mut stopped = Vec::new();
    let mut summary: Option<ShutdownSummary> = None;
    for _ in 0..WorkerKind::STARTUP_ORDER.len() {
        let event = event_rx
            .recv()
            .await
            .expect("shutdown event should be emitted");
        match event {
            ActorRuntimeEvent::WorkerStopped(kind) => stopped.push(kind),
            ActorRuntimeEvent::ShutdownSummary(payload) => summary = Some(payload),
            other => panic!("unexpected event during forced shutdown: {other:?}"),
        }
    }

    assert_eq!(stopped.len(), WorkerKind::STARTUP_ORDER.len() - 1);
    let summary = summary.expect("shutdown summary should be emitted");
    assert_eq!(summary.mode, ShutdownMode::ForcedTimeout);
    assert_eq!(summary.requested_workers, WorkerKind::STARTUP_ORDER.len());
    assert_eq!(summary.stopped_workers, WorkerKind::STARTUP_ORDER.len() - 1);
    assert_eq!(summary.timed_out_workers, vec![WorkerKind::StreamRegistry]);
}

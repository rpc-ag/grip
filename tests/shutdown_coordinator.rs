use grip::error::RuntimeError;
use grip::runtime::actor_graph::{
    ActorGraphOptions, ActorGraphSupervisor, ActorMailboxCapacities, ActorRuntimeEvent,
    ShutdownMode, ShutdownSummary, WorkerKind,
};
use tokio::sync::mpsc;
use tokio::time::{timeout, Duration};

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

fn fixed_capacities(capacity: usize) -> ActorMailboxCapacities {
    ActorMailboxCapacities {
        conn_supervisor: capacity,
        stream_registry: capacity,
        persistence_worker: capacity,
        introspection_worker: capacity,
    }
}

fn fill_inboxes_to_capacity(supervisor: &ActorGraphSupervisor, capacity: usize) {
    for kind in WorkerKind::STARTUP_ORDER {
        for _ in 0..capacity {
            supervisor
                .try_send_control(kind)
                .expect("control message should fit until capacity is reached");
        }

        let err = supervisor
            .try_send_control(kind)
            .expect_err("message beyond capacity should overflow deterministically");

        match err {
            RuntimeError::MailboxOverflow {
                actor,
                capacity: actual_capacity,
            } => {
                assert_eq!(actor, kind);
                assert_eq!(actual_capacity, capacity);
            }
            other => panic!("expected mailbox overflow while preloading inboxes, got {other:?}"),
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

#[tokio::test(flavor = "current_thread")]
async fn shutdown_race_with_inflight_commands_finishes_without_deadlock() {
    const MAILBOX_CAPACITY: usize = 8;
    let (event_tx, mut event_rx) = mpsc::unbounded_channel();
    let supervisor =
        ActorGraphSupervisor::start_with_capacities(event_tx, fixed_capacities(MAILBOX_CAPACITY))
            .await
            .expect("startup should succeed");
    consume_startup_events(&mut event_rx).await;

    fill_inboxes_to_capacity(&supervisor, MAILBOX_CAPACITY);

    let shutdown_result = timeout(Duration::from_secs(1), supervisor.shutdown())
        .await
        .expect("shutdown should finish without deadlocking");
    shutdown_result.expect("shutdown should stay graceful with in-flight commands");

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
            other => panic!("unexpected event during shutdown race test: {other:?}"),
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
async fn shutdown_race_with_inflight_commands_preserves_timeout_cancellation_outcome() {
    const MAILBOX_CAPACITY: usize = 4;
    const GRACE_PERIOD_MS: u64 = 200;

    let (event_tx, mut event_rx) = mpsc::unbounded_channel();
    let options = ActorGraphOptions {
        shutdown_grace_period: Duration::from_millis(GRACE_PERIOD_MS),
        ignore_shutdown_workers: vec![WorkerKind::StreamRegistry],
    };
    let supervisor = ActorGraphSupervisor::start_with_options(
        event_tx,
        fixed_capacities(MAILBOX_CAPACITY),
        options,
    )
    .await
    .expect("startup should succeed");
    consume_startup_events(&mut event_rx).await;

    fill_inboxes_to_capacity(&supervisor, MAILBOX_CAPACITY);

    let err = timeout(Duration::from_secs(1), supervisor.shutdown())
        .await
        .expect("shutdown should return without deadlocking")
        .expect_err("shutdown should time out when a worker ignores cancellation");

    match err {
        RuntimeError::ShutdownTimeout {
            deadline_ms,
            timed_out_workers,
        } => {
            assert_eq!(deadline_ms, GRACE_PERIOD_MS);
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
            other => panic!("unexpected event during forced shutdown race test: {other:?}"),
        }
    }

    assert_eq!(stopped.len(), WorkerKind::STARTUP_ORDER.len() - 1);
    let summary = summary.expect("shutdown summary should be emitted");
    assert_eq!(summary.mode, ShutdownMode::ForcedTimeout);
    assert_eq!(summary.requested_workers, WorkerKind::STARTUP_ORDER.len());
    assert_eq!(summary.stopped_workers, WorkerKind::STARTUP_ORDER.len() - 1);
    assert_eq!(summary.timed_out_workers, vec![WorkerKind::StreamRegistry]);
}

use grip::error::RuntimeError;
use grip::runtime::actor::WorkerKind;
use grip::runtime::actor_graph::ActorGraphSupervisor;
use grip::runtime::mailbox_mode::{MailboxMode, MailboxModeState, MailboxModeTransitionError};
use tokio::sync::mpsc;

#[test]
fn mailbox_mode_state_enforces_linear_transition_order() {
    let mut state = MailboxModeState::new();
    assert_eq!(state.mode(), MailboxMode::Running);

    state
        .transition(MailboxMode::Draining)
        .expect("running -> draining should be valid");
    state
        .transition(MailboxMode::RejectingNew)
        .expect("draining -> rejecting_new should be valid");
    state
        .transition(MailboxMode::Stopped)
        .expect("rejecting_new -> stopped should be valid");

    assert_eq!(state.mode(), MailboxMode::Stopped);
}

#[test]
fn mailbox_mode_state_rejects_out_of_order_transition() {
    let mut state = MailboxModeState::new();
    let err = state
        .transition(MailboxMode::Stopped)
        .expect_err("running -> stopped should be rejected");

    assert_eq!(
        err,
        MailboxModeTransitionError::InvalidTransition {
            from: MailboxMode::Running,
            to: MailboxMode::Stopped,
        }
    );
}

#[tokio::test(flavor = "current_thread")]
async fn actor_graph_rejects_new_control_messages_after_drain_transition() {
    let (event_tx, mut event_rx) = mpsc::unbounded_channel();
    let mut supervisor = ActorGraphSupervisor::start(event_tx)
        .await
        .expect("startup should succeed");

    for _ in 0..WorkerKind::STARTUP_ORDER.len() {
        let _ = event_rx.recv().await.expect("startup event");
    }

    supervisor
        .begin_draining()
        .expect("draining transition should succeed");
    assert_eq!(
        supervisor.worker_mailbox_mode(WorkerKind::ConnSupervisor),
        Some(MailboxMode::Draining)
    );

    let err = supervisor
        .try_send_control(WorkerKind::ConnSupervisor)
        .expect_err("new control traffic should be rejected while draining");
    match err {
        RuntimeError::OperatorFailure { message } => {
            assert!(message.contains("mode=draining"));
        }
        other => panic!("unexpected error variant: {other:?}"),
    }

    supervisor
        .reject_new_mail()
        .expect("rejecting-new transition should succeed");
    assert_eq!(
        supervisor.worker_mailbox_mode(WorkerKind::ConnSupervisor),
        Some(MailboxMode::RejectingNew)
    );

    supervisor
        .shutdown()
        .await
        .expect("shutdown should still complete");
}

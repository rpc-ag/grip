use grip::error::RuntimeError;
use grip::runtime::actor_graph::{ActorGraphSupervisor, ActorMailboxCapacities, WorkerKind};
use miette::Diagnostic;
use tokio::sync::mpsc;

fn tiny_capacity_config() -> ActorMailboxCapacities {
    ActorMailboxCapacities {
        conn_supervisor: 1,
        stream_registry: 1,
        persistence_worker: 1,
        introspection_worker: 1,
    }
}

#[tokio::test(flavor = "current_thread")]
async fn actor_mailbox_overflow_maps_to_deterministic_error_code_per_actor() {
    let (event_tx, _event_rx) = mpsc::unbounded_channel();
    let supervisor = ActorGraphSupervisor::start_with_capacities(event_tx, tiny_capacity_config())
        .await
        .expect("startup should succeed");

    for kind in WorkerKind::STARTUP_ORDER {
        supervisor
            .try_send_control(kind)
            .expect("first control message should fit into mailbox");

        let err = supervisor
            .try_send_control(kind)
            .expect_err("second control message should overflow mailbox");

        match &err {
            RuntimeError::MailboxOverflow { actor, capacity } => {
                assert_eq!(*actor, kind);
                assert_eq!(*capacity, 1);
            }
            other => panic!("expected mailbox overflow, got {other:?}"),
        }

        let code = Diagnostic::code(&err)
            .expect("overflow should expose diagnostic code")
            .to_string();
        assert_eq!(code, kind.overload_error_code());
    }

    supervisor
        .shutdown()
        .await
        .expect("shutdown should remain graceful after overload");
}

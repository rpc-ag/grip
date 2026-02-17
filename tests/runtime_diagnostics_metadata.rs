use grip::domain::connection_fsm::{transition, ConnEvent, ConnState};
use grip::domain::id::SessionId;
use grip::error::{DomainError, RuntimeError};
use grip::runtime::actor::WorkerKind;
use miette::Diagnostic;

fn assert_has_diagnostic_metadata(label: &str, err: &dyn Diagnostic) {
    let code = err
        .code()
        .map(|value| value.to_string())
        .unwrap_or_default();
    let help = err
        .help()
        .map(|value| value.to_string())
        .unwrap_or_default();

    assert!(
        !code.trim().is_empty(),
        "{label} must expose a non-empty diagnostic code"
    );
    assert!(
        !help.trim().is_empty(),
        "{label} must expose non-empty remediation help"
    );
}

#[test]
fn domain_error_variants_expose_operator_facing_diagnostic_metadata() {
    let invalid_id = SessionId::try_from(0_u64).expect_err("zero id must be rejected");
    let invalid_id_err = DomainError::from(invalid_id);
    assert_has_diagnostic_metadata("domain invalid id", &invalid_id_err);

    let illegal_transition = transition(ConnState::Closed, ConnEvent::HandshakeOk)
        .expect_err("closed + handshake_ok transition must fail");
    let illegal_transition_err = DomainError::from(illegal_transition);
    assert_has_diagnostic_metadata("domain illegal transition", &illegal_transition_err);
}

#[test]
fn runtime_error_variants_expose_operator_facing_diagnostic_metadata() {
    let operator_failure = RuntimeError::OperatorFailure {
        message: "edge disconnected".to_string(),
    };
    assert_has_diagnostic_metadata("runtime operator failure", &operator_failure);

    let mailbox_overflow = RuntimeError::MailboxOverflow {
        actor: WorkerKind::PersistenceWorker,
        capacity: 1024,
    };
    assert_has_diagnostic_metadata("runtime mailbox overflow", &mailbox_overflow);

    let shutdown_timeout = RuntimeError::ShutdownTimeout {
        deadline_ms: 5_000,
        timed_out_workers: vec![WorkerKind::StreamRegistry],
    };
    assert_has_diagnostic_metadata("runtime shutdown timeout", &shutdown_timeout);
}

use grip::cli::validation::CliValidationError;
use grip::control_api::ControlApiError;
use grip::domain::connection_fsm::{transition, ConnEvent, ConnState};
use grip::domain::id::ConnectionId;
use grip::error::{DomainError, GripError, RuntimeError, TransportError};
use miette::Diagnostic;
use std::error::Error as StdError;

#[test]
fn cli_validation_error_exposes_stable_diagnostic_code_and_exit_class() {
    let err = GripError::from(CliValidationError::LoginTokenEmpty);
    let code = err.code().expect("code should exist").to_string();
    assert_eq!(code, "grip::cli::login_token_empty");
    assert_eq!(err.exit_code(), 2);
}

#[test]
fn runtime_error_exposes_runtime_exit_class() {
    let err = GripError::from(RuntimeError::OperatorFailure {
        message: "edge disconnected".to_string(),
    });
    let code = err.code().expect("code should exist").to_string();
    assert_eq!(code, "grip::runtime::operator_failure");
    assert_eq!(err.exit_code(), 10);
}

#[test]
fn domain_error_maps_to_top_level_and_preserves_source_chain() {
    let domain = DomainError::from(ConnectionId::try_from(0_u64).expect_err("id must fail"));
    let err = GripError::from(domain);
    let code = err.code().expect("code should exist").to_string();
    assert_eq!(code, "grip::domain::invalid_id");
    assert_eq!(err.exit_code(), 10);

    let mut cursor = StdError::source(&err);
    let mut chain = Vec::new();
    while let Some(source) = cursor {
        chain.push(source.to_string());
        cursor = source.source();
    }
    assert!(
        chain.iter().any(|item| item.contains("must be non-zero")),
        "expected underlying id validation source in chain: {chain:?}"
    );
}

#[test]
fn illegal_transition_maps_to_domain_code() {
    let illegal = transition(ConnState::Closed, ConnEvent::HandshakeOk)
        .expect_err("closed + handshake_ok must be illegal");
    let err = GripError::from(DomainError::from(illegal));

    let code = err.code().expect("code should exist").to_string();
    assert_eq!(code, "grip::domain::illegal_transition");
}

#[test]
fn transport_error_maps_to_top_level_and_preserves_io_source() {
    let err = GripError::from(TransportError::Io {
        operation: "connect",
        source: std::io::Error::new(std::io::ErrorKind::ConnectionRefused, "connection refused"),
    });

    let code = err.code().expect("code should exist").to_string();
    assert_eq!(code, "grip::transport::io_failure");
    assert_eq!(err.exit_code(), 10);

    let mut cursor = StdError::source(&err);
    let mut chain = Vec::new();
    while let Some(source) = cursor {
        chain.push(source.to_string());
        cursor = source.source();
    }
    assert!(
        chain.iter().any(|item| item == "connection refused"),
        "expected io source in chain: {chain:?}"
    );
}

#[test]
fn control_api_idempotency_error_exposes_stable_diagnostic_code_and_exit_class() {
    let err = GripError::from(ControlApiError::IdempotencyPayloadConflict);
    let code = err.code().expect("code should exist").to_string();
    assert_eq!(code, "grip::control_api::idempotency_payload_conflict");
    assert_eq!(err.exit_code(), 10);
}

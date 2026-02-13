use grip::cli::validation::CliValidationError;
use grip::error::GripError;
use miette::Diagnostic;

#[test]
fn cli_validation_error_exposes_stable_diagnostic_code_and_exit_class() {
    let err = GripError::from(CliValidationError::LoginTokenEmpty);
    let code = err.code().expect("code should exist").to_string();
    assert_eq!(code, "grip::cli::login_token_empty");
    assert_eq!(err.exit_code(), 2);
}

#[test]
fn runtime_error_exposes_runtime_exit_class() {
    let err = GripError::OperatorRuntime {
        message: "edge disconnected".to_string(),
    };
    let code = err.code().expect("code should exist").to_string();
    assert_eq!(code, "grip::runtime::operator_failure");
    assert_eq!(err.exit_code(), 10);
}

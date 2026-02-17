use grip::domain::dr_game_day::{
    DeploymentReference, GameDayCadence, GameDayObservation, GameDayValidationError,
    GameDayValidator, ValidationFailure, ENTERPRISE_RPO_TARGET, ENTERPRISE_RTO_TARGET,
    OSS_RPO_TARGET, OSS_RTO_TARGET,
};
use std::time::{Duration, SystemTime};

#[test]
fn game_day_validator_enforces_cto_rto_rpo_targets_for_oss_and_enterprise() {
    let cadence = GameDayCadence::new(Duration::from_secs(30 * 24 * 60 * 60)).expect("cadence");
    let mut validator = GameDayValidator::new(cadence).expect("validator");
    let baseline = SystemTime::UNIX_EPOCH + Duration::from_secs(10_000_000);

    let oss_obs = GameDayObservation::new(
        "oss-gameday-01",
        DeploymentReference::OssReference,
        baseline - Duration::from_secs(60),
        baseline,
        baseline + OSS_RTO_TARGET - Duration::from_secs(5),
        OSS_RPO_TARGET - Duration::from_secs(5),
    )
    .expect("oss observation");

    let enterprise_obs = GameDayObservation::new(
        "ent-gameday-01",
        DeploymentReference::EnterpriseReference,
        baseline - Duration::from_secs(60),
        baseline,
        baseline + ENTERPRISE_RTO_TARGET - Duration::from_secs(5),
        ENTERPRISE_RPO_TARGET - Duration::from_secs(5),
    )
    .expect("enterprise observation");

    validator.record_observation(oss_obs);
    validator.record_observation(enterprise_obs);

    let oss_result = validator
        .validate_reference(
            DeploymentReference::OssReference,
            baseline + Duration::from_secs(1),
        )
        .expect("oss validation");
    let enterprise_result = validator
        .validate_reference(
            DeploymentReference::EnterpriseReference,
            baseline + Duration::from_secs(1),
        )
        .expect("enterprise validation");

    assert!(oss_result.passed);
    assert!(enterprise_result.passed);
    assert!(oss_result.failures.is_empty());
    assert!(enterprise_result.failures.is_empty());
}

#[test]
fn game_day_validator_reports_target_breaches_and_cadence_failures() {
    let cadence = GameDayCadence::new(Duration::from_secs(10)).expect("cadence");
    let mut validator = GameDayValidator::new(cadence).expect("validator");
    let baseline = SystemTime::UNIX_EPOCH + Duration::from_secs(11_000_000);

    let breaching_obs = GameDayObservation::new(
        "oss-gameday-02",
        DeploymentReference::OssReference,
        baseline - Duration::from_secs(100),
        baseline - Duration::from_secs(100),
        baseline - Duration::from_secs(100) + OSS_RTO_TARGET + Duration::from_secs(30),
        OSS_RPO_TARGET + Duration::from_secs(30),
    )
    .expect("breaching observation");
    validator.record_observation(breaching_obs);

    let result = validator
        .validate_reference(DeploymentReference::OssReference, baseline)
        .expect("validation result");
    assert!(!result.passed);
    assert!(result.failures.iter().any(|failure| {
        matches!(
            failure,
            ValidationFailure::CadenceMissed {
                cadence,
                ..
            } if *cadence == Duration::from_secs(10)
        )
    }));
    assert!(result
        .failures
        .iter()
        .any(|failure| matches!(failure, ValidationFailure::RtoExceeded { .. })));
    assert!(result
        .failures
        .iter()
        .any(|failure| matches!(failure, ValidationFailure::RpoExceeded { .. })));
}

#[test]
fn game_day_validator_handles_missing_observation_and_invalid_inputs() {
    assert!(matches!(
        GameDayCadence::new(Duration::ZERO),
        Err(GameDayValidationError::InvalidCadence)
    ));

    let cadence = GameDayCadence::new(Duration::from_secs(60)).expect("cadence");
    let validator = GameDayValidator::new(cadence).expect("validator");
    let baseline = SystemTime::UNIX_EPOCH + Duration::from_secs(12_000_000);
    let missing = validator
        .validate_reference(DeploymentReference::EnterpriseReference, baseline)
        .expect("missing observation result");
    assert!(!missing.passed);
    assert!(missing
        .failures
        .contains(&ValidationFailure::MissingObservation));

    let invalid_id = GameDayObservation::new(
        "   ",
        DeploymentReference::OssReference,
        baseline,
        baseline,
        baseline + Duration::from_secs(1),
        Duration::from_secs(1),
    );
    assert!(matches!(
        invalid_id,
        Err(GameDayValidationError::InvalidGameDayId)
    ));

    let inverted = GameDayObservation::new(
        "inverted",
        DeploymentReference::OssReference,
        baseline,
        baseline + Duration::from_secs(10),
        baseline + Duration::from_secs(9),
        Duration::from_secs(1),
    );
    assert!(matches!(
        inverted,
        Err(GameDayValidationError::TimelineInversion)
    ));
}

use grip::domain::consistency_contract::{
    ConsistencyContractError, ConsistencyContractValidator, ConsistencyFailure,
    ConsistencyScenario, ConsistencyValidationConfig, DataClass, ReplicaSnapshot, ReplicaValue,
};
use grip::domain::region_registry::RegionId;
use std::time::{Duration, SystemTime};

fn replica(region: &str, version: u64, digest: &str) -> ReplicaSnapshot {
    ReplicaSnapshot::with_value(
        RegionId::new(region).expect("region id"),
        ReplicaValue::new(version, digest).expect("replica value"),
    )
}

#[test]
fn strong_data_class_detects_mismatch_under_partition_and_failover() {
    let validator = ConsistencyContractValidator::default();
    let snapshots = vec![
        replica("us-east-1", 10, "digest-a"),
        replica("us-west-2", 9, "digest-b"),
    ];

    let partition = validator.validate_strong(ConsistencyScenario::Partition, &snapshots);
    let failover = validator.validate_strong(ConsistencyScenario::Failover, &snapshots);

    for result in [&partition, &failover] {
        assert_eq!(result.data_class, DataClass::Strong);
        assert!(!result.passed);
        assert!(result
            .failures
            .iter()
            .any(|failure| matches!(failure, ConsistencyFailure::VersionMismatch { .. })));
        assert!(result
            .failures
            .iter()
            .any(|failure| matches!(failure, ConsistencyFailure::DigestMismatch { .. })));
    }
}

#[test]
fn eventual_data_class_requires_convergence_within_target_window() {
    let config = ConsistencyValidationConfig::new(Duration::from_secs(30)).expect("config");
    let validator = ConsistencyContractValidator::new(config).expect("validator");
    let snapshots = vec![
        replica("us-east-1", 20, "digest-c"),
        replica("us-west-2", 20, "digest-c"),
    ];
    let divergence_started_at = SystemTime::UNIX_EPOCH + Duration::from_secs(20_000_000);

    let pass = validator
        .validate_eventual(
            ConsistencyScenario::Failover,
            &snapshots,
            divergence_started_at,
            divergence_started_at + Duration::from_secs(25),
        )
        .expect("eventual pass result");
    assert!(pass.passed);
    assert!(pass.failures.is_empty());

    let fail = validator
        .validate_eventual(
            ConsistencyScenario::Partition,
            &snapshots,
            divergence_started_at,
            divergence_started_at + Duration::from_secs(45),
        )
        .expect("eventual fail result");
    assert!(!fail.passed);
    assert!(fail.failures.iter().any(|failure| {
        matches!(
            failure,
            ConsistencyFailure::ConvergenceDeadlineExceeded {
                target,
                ..
            } if *target == Duration::from_secs(30)
        )
    }));
}

#[test]
fn non_replicated_data_class_requires_single_authority_replica() {
    let validator = ConsistencyContractValidator::default();
    let authority = RegionId::new("us-east-1").expect("authority id");
    let pass = validator.validate_non_replicated(
        ConsistencyScenario::Failover,
        &authority,
        &[
            replica("us-east-1", 30, "digest-nr"),
            ReplicaSnapshot::missing(RegionId::new("us-west-2").expect("region id")),
        ],
    );
    assert!(pass.passed);

    let fail = validator.validate_non_replicated(
        ConsistencyScenario::Failover,
        &authority,
        &[
            replica("us-east-1", 30, "digest-nr"),
            replica("us-west-2", 30, "digest-nr"),
        ],
    );
    assert!(!fail.passed);
    assert!(fail
        .failures
        .iter()
        .any(|failure| matches!(failure, ConsistencyFailure::NonReplicatedLeak { .. })));
}

#[test]
fn validator_rejects_invalid_inputs_and_time_skew() {
    assert!(matches!(
        ConsistencyValidationConfig::new(Duration::ZERO),
        Err(ConsistencyContractError::InvalidEventualConvergenceTarget)
    ));
    assert!(matches!(
        ReplicaValue::new(0, "digest"),
        Err(ConsistencyContractError::InvalidReplicaVersion)
    ));
    assert!(matches!(
        ReplicaValue::new(1, "   "),
        Err(ConsistencyContractError::InvalidReplicaDigest)
    ));

    let validator = ConsistencyContractValidator::default();
    let snapshots = vec![
        replica("us-east-1", 1, "digest"),
        replica("us-west-2", 1, "digest"),
    ];
    let divergence_started_at = SystemTime::UNIX_EPOCH + Duration::from_secs(25_000_000);
    let skew = validator.validate_eventual(
        ConsistencyScenario::Partition,
        &snapshots,
        divergence_started_at + Duration::from_secs(1),
        divergence_started_at,
    );
    assert!(matches!(skew, Err(ConsistencyContractError::TimeSkew)));
}

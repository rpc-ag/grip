use crate::domain::region_registry::RegionId;
use std::time::{Duration, SystemTime};
use thiserror::Error;

pub const DEFAULT_EVENTUAL_MAX_CONVERGENCE: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataClass {
    Strong,
    Eventual,
    NonReplicated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsistencyScenario {
    Partition,
    Failover,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConsistencyValidationConfig {
    pub eventual_max_convergence: Duration,
}

impl ConsistencyValidationConfig {
    pub fn new(eventual_max_convergence: Duration) -> Result<Self, ConsistencyContractError> {
        if eventual_max_convergence.is_zero() {
            return Err(ConsistencyContractError::InvalidEventualConvergenceTarget);
        }
        Ok(Self {
            eventual_max_convergence,
        })
    }
}

impl Default for ConsistencyValidationConfig {
    fn default() -> Self {
        Self {
            eventual_max_convergence: DEFAULT_EVENTUAL_MAX_CONVERGENCE,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplicaValue {
    pub version: u64,
    pub digest: String,
}

impl ReplicaValue {
    pub fn new(version: u64, digest: impl AsRef<str>) -> Result<Self, ConsistencyContractError> {
        if version == 0 {
            return Err(ConsistencyContractError::InvalidReplicaVersion);
        }
        let digest = digest.as_ref().trim();
        if digest.is_empty() {
            return Err(ConsistencyContractError::InvalidReplicaDigest);
        }
        Ok(Self {
            version,
            digest: digest.to_string(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplicaSnapshot {
    pub region_id: RegionId,
    pub value: Option<ReplicaValue>,
}

impl ReplicaSnapshot {
    pub fn with_value(region_id: RegionId, value: ReplicaValue) -> Self {
        Self {
            region_id,
            value: Some(value),
        }
    }

    pub fn missing(region_id: RegionId) -> Self {
        Self {
            region_id,
            value: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConsistencyFailure {
    MissingReplicaValue {
        region_id: String,
    },
    VersionMismatch {
        region_id: String,
        expected: u64,
        found: u64,
    },
    DigestMismatch {
        region_id: String,
        expected: String,
        found: String,
    },
    ConvergenceDeadlineExceeded {
        observed: Duration,
        target: Duration,
    },
    AuthorityMissing {
        authority_region_id: String,
    },
    NonReplicatedLeak {
        region_id: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsistencyValidationResult {
    pub data_class: DataClass,
    pub scenario: ConsistencyScenario,
    pub passed: bool,
    pub failures: Vec<ConsistencyFailure>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ConsistencyContractError {
    #[error("eventual convergence target must be non-zero")]
    InvalidEventualConvergenceTarget,
    #[error("replica version must be non-zero")]
    InvalidReplicaVersion,
    #[error("replica digest must be non-empty")]
    InvalidReplicaDigest,
    #[error("time moved backwards while evaluating convergence")]
    TimeSkew,
}

#[derive(Debug, Clone)]
pub struct ConsistencyContractValidator {
    config: ConsistencyValidationConfig,
}

impl ConsistencyContractValidator {
    pub fn new(config: ConsistencyValidationConfig) -> Result<Self, ConsistencyContractError> {
        let config = ConsistencyValidationConfig::new(config.eventual_max_convergence)?;
        Ok(Self { config })
    }

    pub fn config(&self) -> ConsistencyValidationConfig {
        self.config
    }

    pub fn validate_strong(
        &self,
        scenario: ConsistencyScenario,
        snapshots: &[ReplicaSnapshot],
    ) -> ConsistencyValidationResult {
        let failures = collect_replica_mismatches(snapshots);
        ConsistencyValidationResult {
            data_class: DataClass::Strong,
            scenario,
            passed: failures.is_empty(),
            failures,
        }
    }

    pub fn validate_eventual(
        &self,
        scenario: ConsistencyScenario,
        snapshots: &[ReplicaSnapshot],
        divergence_started_at: SystemTime,
        convergence_observed_at: SystemTime,
    ) -> Result<ConsistencyValidationResult, ConsistencyContractError> {
        let mut failures = collect_replica_mismatches(snapshots);
        let observed = convergence_observed_at
            .duration_since(divergence_started_at)
            .map_err(|_| ConsistencyContractError::TimeSkew)?;
        if observed > self.config.eventual_max_convergence {
            failures.push(ConsistencyFailure::ConvergenceDeadlineExceeded {
                observed,
                target: self.config.eventual_max_convergence,
            });
        }

        Ok(ConsistencyValidationResult {
            data_class: DataClass::Eventual,
            scenario,
            passed: failures.is_empty(),
            failures,
        })
    }

    pub fn validate_non_replicated(
        &self,
        scenario: ConsistencyScenario,
        authority_region_id: &RegionId,
        snapshots: &[ReplicaSnapshot],
    ) -> ConsistencyValidationResult {
        let mut failures = Vec::new();
        let mut authority_has_value = false;

        for snapshot in snapshots {
            if snapshot.region_id == *authority_region_id {
                authority_has_value = snapshot.value.is_some();
                continue;
            }

            if snapshot.value.is_some() {
                failures.push(ConsistencyFailure::NonReplicatedLeak {
                    region_id: snapshot.region_id.as_str().to_string(),
                });
            }
        }

        if !authority_has_value {
            failures.push(ConsistencyFailure::AuthorityMissing {
                authority_region_id: authority_region_id.as_str().to_string(),
            });
        }

        ConsistencyValidationResult {
            data_class: DataClass::NonReplicated,
            scenario,
            passed: failures.is_empty(),
            failures,
        }
    }
}

impl Default for ConsistencyContractValidator {
    fn default() -> Self {
        Self::new(ConsistencyValidationConfig::default())
            .expect("default consistency contract config must be valid")
    }
}

fn collect_replica_mismatches(snapshots: &[ReplicaSnapshot]) -> Vec<ConsistencyFailure> {
    let Some(baseline) = snapshots
        .iter()
        .find_map(|snapshot| snapshot.value.as_ref())
    else {
        return snapshots
            .iter()
            .map(|snapshot| ConsistencyFailure::MissingReplicaValue {
                region_id: snapshot.region_id.as_str().to_string(),
            })
            .collect();
    };

    let mut failures = Vec::new();
    for snapshot in snapshots {
        let Some(value) = snapshot.value.as_ref() else {
            failures.push(ConsistencyFailure::MissingReplicaValue {
                region_id: snapshot.region_id.as_str().to_string(),
            });
            continue;
        };

        if value.version != baseline.version {
            failures.push(ConsistencyFailure::VersionMismatch {
                region_id: snapshot.region_id.as_str().to_string(),
                expected: baseline.version,
                found: value.version,
            });
        }

        if value.digest != baseline.digest {
            failures.push(ConsistencyFailure::DigestMismatch {
                region_id: snapshot.region_id.as_str().to_string(),
                expected: baseline.digest.clone(),
                found: value.digest.clone(),
            });
        }
    }

    failures
}

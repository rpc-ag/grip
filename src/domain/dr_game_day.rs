use std::collections::HashMap;
use std::time::{Duration, SystemTime};
use thiserror::Error;

pub const OSS_RTO_TARGET: Duration = Duration::from_secs(30 * 60);
pub const OSS_RPO_TARGET: Duration = Duration::from_secs(15 * 60);
pub const ENTERPRISE_RTO_TARGET: Duration = Duration::from_secs(10 * 60);
pub const ENTERPRISE_RPO_TARGET: Duration = Duration::from_secs(5 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeploymentReference {
    OssReference,
    EnterpriseReference,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecoveryObjectives {
    pub max_rto: Duration,
    pub max_rpo: Duration,
}

impl DeploymentReference {
    pub fn objectives(self) -> RecoveryObjectives {
        match self {
            Self::OssReference => RecoveryObjectives {
                max_rto: OSS_RTO_TARGET,
                max_rpo: OSS_RPO_TARGET,
            },
            Self::EnterpriseReference => RecoveryObjectives {
                max_rto: ENTERPRISE_RTO_TARGET,
                max_rpo: ENTERPRISE_RPO_TARGET,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GameDayCadence {
    pub interval: Duration,
}

impl GameDayCadence {
    pub fn new(interval: Duration) -> Result<Self, GameDayValidationError> {
        if interval.is_zero() {
            return Err(GameDayValidationError::InvalidCadence);
        }
        Ok(Self { interval })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameDayObservation {
    pub game_day_id: String,
    pub reference: DeploymentReference,
    pub scheduled_at: SystemTime,
    pub started_at: SystemTime,
    pub recovered_at: SystemTime,
    pub observed_rpo: Duration,
}

impl GameDayObservation {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        game_day_id: impl AsRef<str>,
        reference: DeploymentReference,
        scheduled_at: SystemTime,
        started_at: SystemTime,
        recovered_at: SystemTime,
        observed_rpo: Duration,
    ) -> Result<Self, GameDayValidationError> {
        let game_day_id = game_day_id.as_ref().trim();
        if game_day_id.is_empty() {
            return Err(GameDayValidationError::InvalidGameDayId);
        }

        if recovered_at.duration_since(started_at).is_err() {
            return Err(GameDayValidationError::TimelineInversion);
        }

        Ok(Self {
            game_day_id: game_day_id.to_string(),
            reference,
            scheduled_at,
            started_at,
            recovered_at,
            observed_rpo,
        })
    }

    pub fn observed_rto(&self) -> Duration {
        self.recovered_at
            .duration_since(self.started_at)
            .expect("observation validates recovered_at >= started_at")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidationFailure {
    MissingObservation,
    CadenceMissed {
        age: Duration,
        cadence: Duration,
    },
    RtoExceeded {
        observed: Duration,
        target: Duration,
    },
    RpoExceeded {
        observed: Duration,
        target: Duration,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameDayValidationResult {
    pub reference: DeploymentReference,
    pub passed: bool,
    pub observed_rto: Option<Duration>,
    pub observed_rpo: Option<Duration>,
    pub failures: Vec<ValidationFailure>,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum GameDayValidationError {
    #[error("game-day cadence interval must be non-zero")]
    InvalidCadence,
    #[error("game-day id must be non-empty")]
    InvalidGameDayId,
    #[error("game-day timestamps are inverted (recovered_at before started_at)")]
    TimelineInversion,
    #[error("time moved backwards while evaluating game-day schedule age")]
    TimeSkew,
}

#[derive(Debug, Clone)]
pub struct GameDayValidator {
    cadence: GameDayCadence,
    latest_by_reference: HashMap<DeploymentReference, GameDayObservation>,
}

impl GameDayValidator {
    pub fn new(cadence: GameDayCadence) -> Result<Self, GameDayValidationError> {
        let cadence = GameDayCadence::new(cadence.interval)?;
        Ok(Self {
            cadence,
            latest_by_reference: HashMap::new(),
        })
    }

    pub fn cadence(&self) -> GameDayCadence {
        self.cadence
    }

    pub fn record_observation(&mut self, observation: GameDayObservation) {
        let reference = observation.reference;
        let should_replace = self
            .latest_by_reference
            .get(&reference)
            .map(|existing| observation.started_at >= existing.started_at)
            .unwrap_or(true);

        if should_replace {
            self.latest_by_reference.insert(reference, observation);
        }
    }

    pub fn latest_observation(
        &self,
        reference: DeploymentReference,
    ) -> Option<&GameDayObservation> {
        self.latest_by_reference.get(&reference)
    }

    pub fn validate_reference(
        &self,
        reference: DeploymentReference,
        now: SystemTime,
    ) -> Result<GameDayValidationResult, GameDayValidationError> {
        let Some(observation) = self.latest_by_reference.get(&reference) else {
            return Ok(GameDayValidationResult {
                reference,
                passed: false,
                observed_rto: None,
                observed_rpo: None,
                failures: vec![ValidationFailure::MissingObservation],
            });
        };

        let objectives = reference.objectives();
        let observed_rto = observation.observed_rto();
        let observed_rpo = observation.observed_rpo;
        let age = now
            .duration_since(observation.started_at)
            .map_err(|_| GameDayValidationError::TimeSkew)?;

        let mut failures = Vec::new();
        if age > self.cadence.interval {
            failures.push(ValidationFailure::CadenceMissed {
                age,
                cadence: self.cadence.interval,
            });
        }
        if observed_rto > objectives.max_rto {
            failures.push(ValidationFailure::RtoExceeded {
                observed: observed_rto,
                target: objectives.max_rto,
            });
        }
        if observed_rpo > objectives.max_rpo {
            failures.push(ValidationFailure::RpoExceeded {
                observed: observed_rpo,
                target: objectives.max_rpo,
            });
        }

        Ok(GameDayValidationResult {
            reference,
            passed: failures.is_empty(),
            observed_rto: Some(observed_rto),
            observed_rpo: Some(observed_rpo),
            failures,
        })
    }
}

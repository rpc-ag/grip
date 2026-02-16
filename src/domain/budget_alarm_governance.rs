use std::collections::{HashMap, HashSet};
use std::time::{Duration, SystemTime};
use thiserror::Error;

pub const DEFAULT_WARN_ONLY_CALIBRATION_WINDOW: Duration = Duration::from_secs(14 * 24 * 60 * 60);
pub const DEFAULT_MAX_EXCEPTION_TTL: Duration = Duration::from_secs(7 * 24 * 60 * 60);
pub const DEFAULT_MAX_ACTIVE_EXCEPTIONS_PER_CLASS: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BudgetGateClass(String);

impl BudgetGateClass {
    pub fn new(value: impl AsRef<str>) -> Result<Self, BudgetAlarmGovernanceError> {
        let value = value.as_ref().trim();
        if value.is_empty() {
            return Err(BudgetAlarmGovernanceError::InvalidGateClass);
        }
        Ok(Self(value.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BudgetAlarmGovernanceThresholds {
    pub warn_only_calibration_window: Duration,
    pub max_exception_ttl: Duration,
    pub max_active_exceptions_per_class: usize,
}

impl BudgetAlarmGovernanceThresholds {
    pub fn new(
        warn_only_calibration_window: Duration,
        max_exception_ttl: Duration,
        max_active_exceptions_per_class: usize,
    ) -> Result<Self, BudgetAlarmGovernanceError> {
        if warn_only_calibration_window.is_zero() {
            return Err(BudgetAlarmGovernanceError::InvalidCalibrationWindow);
        }
        if max_exception_ttl.is_zero() {
            return Err(BudgetAlarmGovernanceError::InvalidExceptionTtlLimit);
        }
        if max_active_exceptions_per_class == 0 {
            return Err(BudgetAlarmGovernanceError::InvalidActiveExceptionLimit);
        }

        Ok(Self {
            warn_only_calibration_window,
            max_exception_ttl,
            max_active_exceptions_per_class,
        })
    }
}

impl Default for BudgetAlarmGovernanceThresholds {
    fn default() -> Self {
        Self {
            warn_only_calibration_window: DEFAULT_WARN_ONLY_CALIBRATION_WINDOW,
            max_exception_ttl: DEFAULT_MAX_EXCEPTION_TTL,
            max_active_exceptions_per_class: DEFAULT_MAX_ACTIVE_EXCEPTIONS_PER_CLASS,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExceptionApproverRole {
    EngineeringOwner,
    OnCallSre,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BudgetAlarmExceptionRequest {
    pub exception_id: String,
    pub gate_class: BudgetGateClass,
    pub requested_at: SystemTime,
    pub expires_at: SystemTime,
    pub owner: String,
    pub rollback_plan: String,
    pub approvers: Vec<ExceptionApproverRole>,
}

impl BudgetAlarmExceptionRequest {
    pub fn new(
        exception_id: impl AsRef<str>,
        gate_class: BudgetGateClass,
        requested_at: SystemTime,
        expires_at: SystemTime,
        owner: impl AsRef<str>,
        rollback_plan: impl AsRef<str>,
        approvers: Vec<ExceptionApproverRole>,
    ) -> Result<Self, BudgetAlarmGovernanceError> {
        let exception_id = exception_id.as_ref().trim();
        if exception_id.is_empty() {
            return Err(BudgetAlarmGovernanceError::InvalidExceptionId);
        }

        let owner = owner.as_ref().trim();
        if owner.is_empty() {
            return Err(BudgetAlarmGovernanceError::MissingExceptionOwner);
        }

        let rollback_plan = rollback_plan.as_ref().trim();
        if rollback_plan.is_empty() {
            return Err(BudgetAlarmGovernanceError::MissingRollbackPlan);
        }

        Ok(Self {
            exception_id: exception_id.to_string(),
            gate_class,
            requested_at,
            expires_at,
            owner: owner.to_string(),
            rollback_plan: rollback_plan.to_string(),
            approvers,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveBudgetAlarmException {
    pub exception_id: String,
    pub gate_class: BudgetGateClass,
    pub approved_at: SystemTime,
    pub expires_at: SystemTime,
    pub owner: String,
    pub rollback_plan: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BudgetAlarmExceptionRegistry {
    thresholds: BudgetAlarmGovernanceThresholds,
    active_by_class: HashMap<BudgetGateClass, Vec<ActiveBudgetAlarmException>>,
}

impl BudgetAlarmExceptionRegistry {
    pub fn new(
        thresholds: BudgetAlarmGovernanceThresholds,
    ) -> Result<Self, BudgetAlarmGovernanceError> {
        let thresholds = BudgetAlarmGovernanceThresholds::new(
            thresholds.warn_only_calibration_window,
            thresholds.max_exception_ttl,
            thresholds.max_active_exceptions_per_class,
        )?;
        Ok(Self {
            thresholds,
            active_by_class: HashMap::new(),
        })
    }

    pub fn thresholds(&self) -> BudgetAlarmGovernanceThresholds {
        self.thresholds
    }

    pub fn activate_exception(
        &mut self,
        request: BudgetAlarmExceptionRequest,
        approved_at: SystemTime,
    ) -> Result<ActiveBudgetAlarmException, BudgetAlarmGovernanceError> {
        if approved_at.duration_since(request.requested_at).is_err() {
            return Err(BudgetAlarmGovernanceError::ExceptionTimelineInversion);
        }

        let ttl = request
            .expires_at
            .duration_since(approved_at)
            .map_err(|_| BudgetAlarmGovernanceError::ExceptionAlreadyExpired)?;
        if ttl.is_zero() || ttl > self.thresholds.max_exception_ttl {
            return Err(BudgetAlarmGovernanceError::ExceptionTtlExceeded {
                observed: ttl,
                max: self.thresholds.max_exception_ttl,
            });
        }

        let approvers = request.approvers.into_iter().collect::<HashSet<_>>();
        if !approvers.contains(&ExceptionApproverRole::EngineeringOwner)
            || !approvers.contains(&ExceptionApproverRole::OnCallSre)
        {
            return Err(BudgetAlarmGovernanceError::DualApprovalRequired);
        }

        self.prune_expired(approved_at);
        let active = self
            .active_by_class
            .entry(request.gate_class.clone())
            .or_default();
        if active.len() >= self.thresholds.max_active_exceptions_per_class {
            return Err(BudgetAlarmGovernanceError::MaxActiveExceptionsReached {
                gate_class: request.gate_class.as_str().to_string(),
                max: self.thresholds.max_active_exceptions_per_class,
            });
        }

        let active_exception = ActiveBudgetAlarmException {
            exception_id: request.exception_id,
            gate_class: request.gate_class,
            approved_at,
            expires_at: request.expires_at,
            owner: request.owner,
            rollback_plan: request.rollback_plan,
        };
        active.push(active_exception.clone());
        Ok(active_exception)
    }

    pub fn active_exception_for(
        &self,
        gate_class: &BudgetGateClass,
        now: SystemTime,
    ) -> Option<&ActiveBudgetAlarmException> {
        self.active_by_class.get(gate_class).and_then(|exceptions| {
            exceptions
                .iter()
                .filter(|exception| now.duration_since(exception.expires_at).is_err())
                .min_by_key(|exception| exception.expires_at)
        })
    }

    pub fn active_count_for(&self, gate_class: &BudgetGateClass, now: SystemTime) -> usize {
        self.active_by_class
            .get(gate_class)
            .map(|exceptions| {
                exceptions
                    .iter()
                    .filter(|exception| now.duration_since(exception.expires_at).is_err())
                    .count()
            })
            .unwrap_or(0)
    }

    pub fn prune_expired(&mut self, now: SystemTime) {
        self.active_by_class.retain(|_, exceptions| {
            exceptions.retain(|exception| now.duration_since(exception.expires_at).is_err());
            !exceptions.is_empty()
        });
    }
}

impl Default for BudgetAlarmExceptionRegistry {
    fn default() -> Self {
        Self::new(BudgetAlarmGovernanceThresholds::default())
            .expect("default budget alarm governance thresholds must be valid")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BudgetAlarmObservation {
    pub gate_class: BudgetGateClass,
    pub introduced_at: SystemTime,
    pub breached: bool,
    pub baseline_coverage_present: bool,
}

impl BudgetAlarmObservation {
    pub fn new(
        gate_class: BudgetGateClass,
        introduced_at: SystemTime,
        breached: bool,
        baseline_coverage_present: bool,
    ) -> Self {
        Self {
            gate_class,
            introduced_at,
            breached,
            baseline_coverage_present,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BudgetGateMode {
    WarnOnly,
    HardBlock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BudgetAlarmDecision {
    WithinBudget,
    WarnOnlyCalibration,
    WarnOnlyMissingBaselineCoverage,
    HardBlock,
    HardBlockBypassedWithException,
}

impl BudgetAlarmDecision {
    pub fn label(self) -> &'static str {
        match self {
            Self::WithinBudget => "within_budget",
            Self::WarnOnlyCalibration => "warn_only_calibration",
            Self::WarnOnlyMissingBaselineCoverage => "warn_only_missing_baseline",
            Self::HardBlock => "hard_block",
            Self::HardBlockBypassedWithException => "hard_block_bypassed_with_exception",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BudgetAlarmResult {
    pub gate_class: BudgetGateClass,
    pub mode: BudgetGateMode,
    pub breached: bool,
    pub decision: BudgetAlarmDecision,
    pub active_exception_id: Option<String>,
    pub allow_deploy: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BudgetAlarmEvaluation {
    pub passed: bool,
    pub results: Vec<BudgetAlarmResult>,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum BudgetAlarmGovernanceError {
    #[error("budget gate class must be non-empty")]
    InvalidGateClass,
    #[error("warn-only calibration window must be non-zero")]
    InvalidCalibrationWindow,
    #[error("exception ttl limit must be non-zero")]
    InvalidExceptionTtlLimit,
    #[error("maximum active exceptions per class must be >= 1")]
    InvalidActiveExceptionLimit,
    #[error("exception id must be non-empty")]
    InvalidExceptionId,
    #[error("exception owner must be non-empty")]
    MissingExceptionOwner,
    #[error("exception rollback plan must be non-empty")]
    MissingRollbackPlan,
    #[error("exception timeline is inverted")]
    ExceptionTimelineInversion,
    #[error("exception is already expired at approval time")]
    ExceptionAlreadyExpired,
    #[error("exception ttl exceeded: observed={observed:?} max={max:?}")]
    ExceptionTtlExceeded { observed: Duration, max: Duration },
    #[error("dual approval required from engineering owner and on-call SRE")]
    DualApprovalRequired,
    #[error("maximum active exceptions reached for gate class '{gate_class}' (max={max})")]
    MaxActiveExceptionsReached { gate_class: String, max: usize },
    #[error("time moved backwards while evaluating budget gate age")]
    TimeSkew,
}

pub fn evaluate_budget_alarms(
    observations: &[BudgetAlarmObservation],
    now: SystemTime,
    registry: &BudgetAlarmExceptionRegistry,
    thresholds: BudgetAlarmGovernanceThresholds,
) -> Result<BudgetAlarmEvaluation, BudgetAlarmGovernanceError> {
    let thresholds = BudgetAlarmGovernanceThresholds::new(
        thresholds.warn_only_calibration_window,
        thresholds.max_exception_ttl,
        thresholds.max_active_exceptions_per_class,
    )?;

    let mut results = Vec::with_capacity(observations.len());
    for observation in observations {
        results.push(evaluate_one(observation, now, registry, thresholds)?);
    }

    let passed = results.iter().all(|result| result.allow_deploy);
    Ok(BudgetAlarmEvaluation { passed, results })
}

pub fn render_budget_alarm_report_markdown(
    now: SystemTime,
    thresholds: BudgetAlarmGovernanceThresholds,
    evaluation: &BudgetAlarmEvaluation,
) -> String {
    let mut markdown = String::new();
    markdown.push_str("# Phase 04 Budget Alarm Governance Report\n\n");
    markdown.push_str("| Gate Class | Breached | Mode | Decision | Exception | Deploy Allowed |\n");
    markdown.push_str("| --- | --- | --- | --- | --- | --- |\n");

    for result in &evaluation.results {
        let breached = if result.breached { "yes" } else { "no" };
        let mode = match result.mode {
            BudgetGateMode::WarnOnly => "warn-only",
            BudgetGateMode::HardBlock => "hard-block",
        };
        let exception_id = result.active_exception_id.as_deref().unwrap_or("-");
        let deploy_allowed = if result.allow_deploy { "yes" } else { "no" };
        markdown.push_str(&format!(
            "| `{}` | {} | {} | `{}` | `{}` | {} |\n",
            result.gate_class.as_str(),
            breached,
            mode,
            result.decision.label(),
            exception_id,
            deploy_allowed
        ));
    }

    markdown.push('\n');
    markdown.push_str("## Governance Thresholds\n\n");
    markdown.push_str(&format!(
        "- warn-only calibration window: `{}` days\n- exception ttl max: `{}` days\n- max active exceptions per class: `{}`\n\n",
        thresholds.warn_only_calibration_window.as_secs() / (24 * 60 * 60),
        thresholds.max_exception_ttl.as_secs() / (24 * 60 * 60),
        thresholds.max_active_exceptions_per_class
    ));
    markdown.push_str(&format!(
        "## Decision\n\n- overall result: **{}**\n",
        if evaluation.passed { "pass" } else { "fail" }
    ));

    if let Ok(epoch) = now.duration_since(SystemTime::UNIX_EPOCH) {
        markdown.push_str(&format!(
            "- evaluation timestamp: `{}s` since unix epoch\n",
            epoch.as_secs()
        ));
    }

    markdown
}

fn evaluate_one(
    observation: &BudgetAlarmObservation,
    now: SystemTime,
    registry: &BudgetAlarmExceptionRegistry,
    thresholds: BudgetAlarmGovernanceThresholds,
) -> Result<BudgetAlarmResult, BudgetAlarmGovernanceError> {
    let gate_age = now
        .duration_since(observation.introduced_at)
        .map_err(|_| BudgetAlarmGovernanceError::TimeSkew)?;

    let mode = if gate_age < thresholds.warn_only_calibration_window
        || !observation.baseline_coverage_present
    {
        BudgetGateMode::WarnOnly
    } else {
        BudgetGateMode::HardBlock
    };

    if !observation.breached {
        return Ok(BudgetAlarmResult {
            gate_class: observation.gate_class.clone(),
            mode,
            breached: false,
            decision: BudgetAlarmDecision::WithinBudget,
            active_exception_id: None,
            allow_deploy: true,
        });
    }

    match mode {
        BudgetGateMode::WarnOnly => {
            let decision = if gate_age < thresholds.warn_only_calibration_window {
                BudgetAlarmDecision::WarnOnlyCalibration
            } else {
                BudgetAlarmDecision::WarnOnlyMissingBaselineCoverage
            };

            Ok(BudgetAlarmResult {
                gate_class: observation.gate_class.clone(),
                mode,
                breached: true,
                decision,
                active_exception_id: None,
                allow_deploy: true,
            })
        }
        BudgetGateMode::HardBlock => {
            if let Some(active_exception) =
                registry.active_exception_for(&observation.gate_class, now)
            {
                return Ok(BudgetAlarmResult {
                    gate_class: observation.gate_class.clone(),
                    mode,
                    breached: true,
                    decision: BudgetAlarmDecision::HardBlockBypassedWithException,
                    active_exception_id: Some(active_exception.exception_id.clone()),
                    allow_deploy: true,
                });
            }

            Ok(BudgetAlarmResult {
                gate_class: observation.gate_class.clone(),
                mode,
                breached: true,
                decision: BudgetAlarmDecision::HardBlock,
                active_exception_id: None,
                allow_deploy: false,
            })
        }
    }
}

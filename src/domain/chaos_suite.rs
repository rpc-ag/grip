use crate::domain::region_registry::{
    DEFAULT_HEALTH_PROPAGATION_P99_BUDGET, DEFAULT_STALE_HEALTH_CUTOFF,
};
use std::time::Duration;
use thiserror::Error;

pub const DEFAULT_DEPENDENCY_RECOVERY_MAX: Duration = Duration::from_secs(60);
pub const DEFAULT_DEPENDENCY_RECOVERY_MIN_BPS: u16 = 9_900;
pub const DEFAULT_CONTROL_PLANE_SATURATION_MAX: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChaosSuiteThresholds {
    pub dependency_recovery_max: Duration,
    pub dependency_recovery_min_bps: u16,
    pub region_propagation_p99_max: Duration,
    pub region_stale_health_max: Duration,
    pub control_plane_saturation_max: Duration,
}

impl ChaosSuiteThresholds {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        dependency_recovery_max: Duration,
        dependency_recovery_min_bps: u16,
        region_propagation_p99_max: Duration,
        region_stale_health_max: Duration,
        control_plane_saturation_max: Duration,
    ) -> Result<Self, ChaosSuiteError> {
        if dependency_recovery_max.is_zero() {
            return Err(ChaosSuiteError::InvalidDependencyRecoveryMax);
        }
        if !(1..=10_000).contains(&dependency_recovery_min_bps) {
            return Err(ChaosSuiteError::InvalidDependencyRecoveryMinBps);
        }
        if region_propagation_p99_max.is_zero() {
            return Err(ChaosSuiteError::InvalidRegionPropagationBudget);
        }
        if region_stale_health_max.is_zero() {
            return Err(ChaosSuiteError::InvalidRegionStaleHealthBudget);
        }
        if control_plane_saturation_max.is_zero() {
            return Err(ChaosSuiteError::InvalidControlPlaneSaturationBudget);
        }

        Ok(Self {
            dependency_recovery_max,
            dependency_recovery_min_bps,
            region_propagation_p99_max,
            region_stale_health_max,
            control_plane_saturation_max,
        })
    }
}

impl Default for ChaosSuiteThresholds {
    fn default() -> Self {
        Self {
            dependency_recovery_max: DEFAULT_DEPENDENCY_RECOVERY_MAX,
            dependency_recovery_min_bps: DEFAULT_DEPENDENCY_RECOVERY_MIN_BPS,
            region_propagation_p99_max: DEFAULT_HEALTH_PROPAGATION_P99_BUDGET,
            region_stale_health_max: DEFAULT_STALE_HEALTH_CUTOFF,
            control_plane_saturation_max: DEFAULT_CONTROL_PLANE_SATURATION_MAX,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DependencyOutageObservation {
    pub recovered_sessions_bps: u16,
    pub recovery_time: Duration,
}

impl DependencyOutageObservation {
    pub fn new(
        recovered_sessions_bps: u16,
        recovery_time: Duration,
    ) -> Result<Self, ChaosSuiteError> {
        if recovered_sessions_bps > 10_000 {
            return Err(ChaosSuiteError::InvalidRecoveredSessionsBps);
        }

        Ok(Self {
            recovered_sessions_bps,
            recovery_time,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegionPartitionObservation {
    pub propagation_p99: Duration,
    pub max_stale_health_age: Duration,
}

impl RegionPartitionObservation {
    pub fn new(
        propagation_p99: Duration,
        max_stale_health_age: Duration,
    ) -> Result<Self, ChaosSuiteError> {
        if propagation_p99.is_zero() {
            return Err(ChaosSuiteError::InvalidObservedPropagation);
        }
        if max_stale_health_age.is_zero() {
            return Err(ChaosSuiteError::InvalidObservedStaleHealthAge);
        }

        Ok(Self {
            propagation_p99,
            max_stale_health_age,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControlPlaneOverloadObservation {
    pub saturation_above_90: Duration,
    pub reject_on_overflow: bool,
    pub silent_drop_count: u64,
}

impl ControlPlaneOverloadObservation {
    pub fn new(
        saturation_above_90: Duration,
        reject_on_overflow: bool,
        silent_drop_count: u64,
    ) -> Result<Self, ChaosSuiteError> {
        if saturation_above_90.is_zero() {
            return Err(ChaosSuiteError::InvalidObservedSaturationDuration);
        }
        Ok(Self {
            saturation_above_90,
            reject_on_overflow,
            silent_drop_count,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChaosScenario {
    DependencyOutage,
    RegionPartition,
    ControlPlaneOverload,
}

impl ChaosScenario {
    pub fn label(self) -> &'static str {
        match self {
            Self::DependencyOutage => "dependency_outage",
            Self::RegionPartition => "region_partition",
            Self::ControlPlaneOverload => "control_plane_overload",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChaosFailure {
    DependencyRecoveryRateBelowTarget {
        observed_bps: u16,
        target_bps: u16,
    },
    DependencyRecoveryTimeExceeded {
        observed: Duration,
        target: Duration,
    },
    RegionPropagationExceeded {
        observed: Duration,
        target: Duration,
    },
    RegionStaleHealthExceeded {
        observed: Duration,
        target: Duration,
    },
    ControlPlaneSaturationExceeded {
        observed: Duration,
        target: Duration,
    },
    OverflowRejectPolicyDisabled,
    SilentDropDetected {
        count: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChaosScenarioResult {
    pub scenario: ChaosScenario,
    pub passed: bool,
    pub failures: Vec<ChaosFailure>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChaosSuiteEvaluation {
    pub passed: bool,
    pub results: Vec<ChaosScenarioResult>,
}

impl ChaosSuiteEvaluation {
    pub fn failed_scenarios(&self) -> Vec<ChaosScenario> {
        self.results
            .iter()
            .filter_map(|result| (!result.passed).then_some(result.scenario))
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ChaosSuiteError {
    #[error("dependency recovery max duration must be non-zero")]
    InvalidDependencyRecoveryMax,
    #[error("dependency recovery minimum bps must be in range 1..=10000")]
    InvalidDependencyRecoveryMinBps,
    #[error("region propagation p99 budget must be non-zero")]
    InvalidRegionPropagationBudget,
    #[error("region stale-health budget must be non-zero")]
    InvalidRegionStaleHealthBudget,
    #[error("control-plane saturation budget must be non-zero")]
    InvalidControlPlaneSaturationBudget,
    #[error("recovered sessions bps must be in range 0..=10000")]
    InvalidRecoveredSessionsBps,
    #[error("observed region propagation p99 must be non-zero")]
    InvalidObservedPropagation,
    #[error("observed stale-health age must be non-zero")]
    InvalidObservedStaleHealthAge,
    #[error("observed control-plane saturation duration must be non-zero")]
    InvalidObservedSaturationDuration,
}

pub fn evaluate_chaos_suite(
    dependency_outage: DependencyOutageObservation,
    region_partition: RegionPartitionObservation,
    control_plane_overload: ControlPlaneOverloadObservation,
    thresholds: ChaosSuiteThresholds,
) -> ChaosSuiteEvaluation {
    let dependency_result = evaluate_dependency_outage(dependency_outage, thresholds);
    let region_result = evaluate_region_partition(region_partition, thresholds);
    let overload_result = evaluate_control_plane_overload(control_plane_overload, thresholds);
    let results = vec![dependency_result, region_result, overload_result];
    let passed = results.iter().all(|result| result.passed);
    ChaosSuiteEvaluation { passed, results }
}

pub fn render_chaos_suite_report_markdown(
    dependency_outage: DependencyOutageObservation,
    region_partition: RegionPartitionObservation,
    control_plane_overload: ControlPlaneOverloadObservation,
    thresholds: ChaosSuiteThresholds,
    evaluation: &ChaosSuiteEvaluation,
) -> String {
    let mut markdown = String::new();
    markdown.push_str("# Phase 04 Chaos Suite Report\n\n");
    markdown.push_str("| Scenario | Status |\n");
    markdown.push_str("| --- | --- |\n");
    for result in &evaluation.results {
        let status = if result.passed { "pass" } else { "fail" };
        markdown.push_str(&format!("| `{}` | {} |\n", result.scenario.label(), status));
    }
    markdown.push('\n');
    markdown.push_str("## Observations\n\n");
    markdown.push_str(&format!(
        "- dependency outage: recovered_sessions_bps=`{}`, recovery_time_secs=`{}`\n",
        dependency_outage.recovered_sessions_bps,
        dependency_outage.recovery_time.as_secs()
    ));
    markdown.push_str(&format!(
        "- region partition: propagation_p99_secs=`{}`, max_stale_health_age_secs=`{}`\n",
        region_partition.propagation_p99.as_secs(),
        region_partition.max_stale_health_age.as_secs()
    ));
    markdown.push_str(&format!(
        "- control-plane overload: saturation_above_90_secs=`{}`, reject_on_overflow=`{}`, silent_drop_count=`{}`\n\n",
        control_plane_overload.saturation_above_90.as_secs(),
        control_plane_overload.reject_on_overflow,
        control_plane_overload.silent_drop_count
    ));
    markdown.push_str("## Thresholds\n\n");
    markdown.push_str(&format!(
        "- dependency recovery max: `{}`s\n- dependency recovery min: `{}` bps\n- region propagation p99 max: `{}`s\n- region stale-health max: `{}`s\n- control-plane saturation above 90% max: `{}`s\n\n",
        thresholds.dependency_recovery_max.as_secs(),
        thresholds.dependency_recovery_min_bps,
        thresholds.region_propagation_p99_max.as_secs(),
        thresholds.region_stale_health_max.as_secs(),
        thresholds.control_plane_saturation_max.as_secs()
    ));
    markdown.push_str(&format!(
        "## Decision\n\n- overall result: **{}**\n",
        if evaluation.passed { "pass" } else { "fail" }
    ));

    if !evaluation.passed {
        markdown.push_str("\n## Failures\n\n");
        for result in &evaluation.results {
            for failure in &result.failures {
                markdown.push_str(&format!(
                    "- `{}`: {}\n",
                    result.scenario.label(),
                    failure_summary(failure)
                ));
            }
        }
    }

    markdown
}

fn evaluate_dependency_outage(
    observation: DependencyOutageObservation,
    thresholds: ChaosSuiteThresholds,
) -> ChaosScenarioResult {
    let mut failures = Vec::new();
    if observation.recovered_sessions_bps < thresholds.dependency_recovery_min_bps {
        failures.push(ChaosFailure::DependencyRecoveryRateBelowTarget {
            observed_bps: observation.recovered_sessions_bps,
            target_bps: thresholds.dependency_recovery_min_bps,
        });
    }
    if observation.recovery_time > thresholds.dependency_recovery_max {
        failures.push(ChaosFailure::DependencyRecoveryTimeExceeded {
            observed: observation.recovery_time,
            target: thresholds.dependency_recovery_max,
        });
    }

    ChaosScenarioResult {
        scenario: ChaosScenario::DependencyOutage,
        passed: failures.is_empty(),
        failures,
    }
}

fn evaluate_region_partition(
    observation: RegionPartitionObservation,
    thresholds: ChaosSuiteThresholds,
) -> ChaosScenarioResult {
    let mut failures = Vec::new();
    if observation.propagation_p99 > thresholds.region_propagation_p99_max {
        failures.push(ChaosFailure::RegionPropagationExceeded {
            observed: observation.propagation_p99,
            target: thresholds.region_propagation_p99_max,
        });
    }
    if observation.max_stale_health_age > thresholds.region_stale_health_max {
        failures.push(ChaosFailure::RegionStaleHealthExceeded {
            observed: observation.max_stale_health_age,
            target: thresholds.region_stale_health_max,
        });
    }

    ChaosScenarioResult {
        scenario: ChaosScenario::RegionPartition,
        passed: failures.is_empty(),
        failures,
    }
}

fn evaluate_control_plane_overload(
    observation: ControlPlaneOverloadObservation,
    thresholds: ChaosSuiteThresholds,
) -> ChaosScenarioResult {
    let mut failures = Vec::new();
    if observation.saturation_above_90 > thresholds.control_plane_saturation_max {
        failures.push(ChaosFailure::ControlPlaneSaturationExceeded {
            observed: observation.saturation_above_90,
            target: thresholds.control_plane_saturation_max,
        });
    }
    if !observation.reject_on_overflow {
        failures.push(ChaosFailure::OverflowRejectPolicyDisabled);
    }
    if observation.silent_drop_count > 0 {
        failures.push(ChaosFailure::SilentDropDetected {
            count: observation.silent_drop_count,
        });
    }

    ChaosScenarioResult {
        scenario: ChaosScenario::ControlPlaneOverload,
        passed: failures.is_empty(),
        failures,
    }
}

fn failure_summary(failure: &ChaosFailure) -> String {
    match failure {
        ChaosFailure::DependencyRecoveryRateBelowTarget {
            observed_bps,
            target_bps,
        } => format!(
            "dependency recovered sessions below target: observed={}bps target={}bps",
            observed_bps, target_bps
        ),
        ChaosFailure::DependencyRecoveryTimeExceeded { observed, target } => format!(
            "dependency recovery time exceeded: observed={}s target={}s",
            observed.as_secs(),
            target.as_secs()
        ),
        ChaosFailure::RegionPropagationExceeded { observed, target } => format!(
            "region propagation p99 exceeded: observed={}s target={}s",
            observed.as_secs(),
            target.as_secs()
        ),
        ChaosFailure::RegionStaleHealthExceeded { observed, target } => format!(
            "region stale-health age exceeded: observed={}s target={}s",
            observed.as_secs(),
            target.as_secs()
        ),
        ChaosFailure::ControlPlaneSaturationExceeded { observed, target } => format!(
            "control-plane saturation >90% duration exceeded: observed={}s target={}s",
            observed.as_secs(),
            target.as_secs()
        ),
        ChaosFailure::OverflowRejectPolicyDisabled => {
            "control-plane overload did not enforce reject-on-overflow".to_string()
        }
        ChaosFailure::SilentDropDetected { count } => {
            format!("control-plane overload observed silent drops: count={count}")
        }
    }
}

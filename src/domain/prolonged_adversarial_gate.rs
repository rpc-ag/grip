use std::time::Duration;
use thiserror::Error;

pub const DEFAULT_MIN_CAMPAIGN_DURATION: Duration = Duration::from_secs(6 * 60 * 60);
pub const DEFAULT_MIN_FAILURE_INJECTION_RUNS: u32 = 200;
pub const DEFAULT_MIN_FAILURE_INJECTION_PASS_RATE_BPS: u16 = 9_900;
pub const DEFAULT_MAX_CONTROL_PLANE_P99_LATENCY_MS: u32 = 750;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProlongedAdversarialGateThresholds {
    pub min_campaign_duration: Duration,
    pub min_failure_injection_runs: u32,
    pub min_failure_injection_pass_rate_bps: u16,
    pub max_control_plane_p99_latency_ms: u32,
}

impl ProlongedAdversarialGateThresholds {
    pub fn new(
        min_campaign_duration: Duration,
        min_failure_injection_runs: u32,
        min_failure_injection_pass_rate_bps: u16,
        max_control_plane_p99_latency_ms: u32,
    ) -> Result<Self, ProlongedAdversarialGateError> {
        if min_campaign_duration.is_zero() {
            return Err(ProlongedAdversarialGateError::InvalidCampaignDurationThreshold);
        }
        if min_failure_injection_runs == 0 {
            return Err(ProlongedAdversarialGateError::InvalidFailureInjectionRunThreshold);
        }
        if !(1..=10_000).contains(&min_failure_injection_pass_rate_bps) {
            return Err(ProlongedAdversarialGateError::InvalidFailureInjectionPassRateThreshold);
        }
        if max_control_plane_p99_latency_ms == 0 {
            return Err(ProlongedAdversarialGateError::InvalidControlPlaneLatencyThreshold);
        }

        Ok(Self {
            min_campaign_duration,
            min_failure_injection_runs,
            min_failure_injection_pass_rate_bps,
            max_control_plane_p99_latency_ms,
        })
    }
}

impl Default for ProlongedAdversarialGateThresholds {
    fn default() -> Self {
        Self {
            min_campaign_duration: DEFAULT_MIN_CAMPAIGN_DURATION,
            min_failure_injection_runs: DEFAULT_MIN_FAILURE_INJECTION_RUNS,
            min_failure_injection_pass_rate_bps: DEFAULT_MIN_FAILURE_INJECTION_PASS_RATE_BPS,
            max_control_plane_p99_latency_ms: DEFAULT_MAX_CONTROL_PLANE_P99_LATENCY_MS,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProlongedAdversarialObservation {
    pub campaign_duration: Duration,
    pub failure_injection_runs: u32,
    pub failure_injection_pass_rate_bps: u16,
    pub chaos_suite_passed: bool,
    pub chaos_failed_scenarios: u8,
    pub control_plane_p99_latency_ms: u32,
    pub unauthorized_bypass_count: u32,
    pub sandbox_escape_count: u32,
    pub runtime_panic_count: u32,
}

impl ProlongedAdversarialObservation {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        campaign_duration: Duration,
        failure_injection_runs: u32,
        failure_injection_pass_rate_bps: u16,
        chaos_suite_passed: bool,
        chaos_failed_scenarios: u8,
        control_plane_p99_latency_ms: u32,
        unauthorized_bypass_count: u32,
        sandbox_escape_count: u32,
        runtime_panic_count: u32,
    ) -> Result<Self, ProlongedAdversarialGateError> {
        if campaign_duration.is_zero() {
            return Err(ProlongedAdversarialGateError::InvalidObservedCampaignDuration);
        }
        if failure_injection_runs == 0 {
            return Err(ProlongedAdversarialGateError::InvalidObservedFailureInjectionRuns);
        }
        if failure_injection_pass_rate_bps > 10_000 {
            return Err(ProlongedAdversarialGateError::InvalidObservedFailureInjectionPassRate);
        }
        if control_plane_p99_latency_ms == 0 {
            return Err(ProlongedAdversarialGateError::InvalidObservedControlPlaneLatency);
        }

        Ok(Self {
            campaign_duration,
            failure_injection_runs,
            failure_injection_pass_rate_bps,
            chaos_suite_passed,
            chaos_failed_scenarios,
            control_plane_p99_latency_ms,
            unauthorized_bypass_count,
            sandbox_escape_count,
            runtime_panic_count,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProlongedAdversarialGateFailure {
    CampaignDurationTooShort {
        observed: Duration,
        minimum: Duration,
    },
    FailureInjectionRunsBelowMinimum {
        observed: u32,
        minimum: u32,
    },
    FailureInjectionPassRateBelowMinimum {
        observed_bps: u16,
        minimum_bps: u16,
    },
    ChaosSuiteFailureDetected {
        failed_scenarios: u8,
    },
    ControlPlaneLatencyExceeded {
        observed_ms: u32,
        maximum_ms: u32,
    },
    UnauthorizedBypassDetected {
        count: u32,
    },
    SandboxEscapeDetected {
        count: u32,
    },
    RuntimePanicDetected {
        count: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProlongedAdversarialGateEvaluation {
    pub passed: bool,
    pub failures: Vec<ProlongedAdversarialGateFailure>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ProlongedAdversarialGateError {
    #[error("campaign duration threshold must be non-zero")]
    InvalidCampaignDurationThreshold,
    #[error("failure injection run threshold must be non-zero")]
    InvalidFailureInjectionRunThreshold,
    #[error("failure injection pass-rate threshold must be in range 1..=10000")]
    InvalidFailureInjectionPassRateThreshold,
    #[error("control-plane p99 latency threshold must be non-zero")]
    InvalidControlPlaneLatencyThreshold,
    #[error("observed campaign duration must be non-zero")]
    InvalidObservedCampaignDuration,
    #[error("observed failure injection runs must be non-zero")]
    InvalidObservedFailureInjectionRuns,
    #[error("observed failure injection pass rate must be in range 0..=10000")]
    InvalidObservedFailureInjectionPassRate,
    #[error("observed control-plane p99 latency must be non-zero")]
    InvalidObservedControlPlaneLatency,
}

pub fn evaluate_prolonged_adversarial_gate(
    observation: ProlongedAdversarialObservation,
    thresholds: ProlongedAdversarialGateThresholds,
) -> ProlongedAdversarialGateEvaluation {
    let mut failures = Vec::new();

    if observation.campaign_duration < thresholds.min_campaign_duration {
        failures.push(ProlongedAdversarialGateFailure::CampaignDurationTooShort {
            observed: observation.campaign_duration,
            minimum: thresholds.min_campaign_duration,
        });
    }
    if observation.failure_injection_runs < thresholds.min_failure_injection_runs {
        failures.push(
            ProlongedAdversarialGateFailure::FailureInjectionRunsBelowMinimum {
                observed: observation.failure_injection_runs,
                minimum: thresholds.min_failure_injection_runs,
            },
        );
    }
    if observation.failure_injection_pass_rate_bps < thresholds.min_failure_injection_pass_rate_bps
    {
        failures.push(
            ProlongedAdversarialGateFailure::FailureInjectionPassRateBelowMinimum {
                observed_bps: observation.failure_injection_pass_rate_bps,
                minimum_bps: thresholds.min_failure_injection_pass_rate_bps,
            },
        );
    }
    if !observation.chaos_suite_passed || observation.chaos_failed_scenarios > 0 {
        failures.push(ProlongedAdversarialGateFailure::ChaosSuiteFailureDetected {
            failed_scenarios: observation.chaos_failed_scenarios,
        });
    }
    if observation.control_plane_p99_latency_ms > thresholds.max_control_plane_p99_latency_ms {
        failures.push(
            ProlongedAdversarialGateFailure::ControlPlaneLatencyExceeded {
                observed_ms: observation.control_plane_p99_latency_ms,
                maximum_ms: thresholds.max_control_plane_p99_latency_ms,
            },
        );
    }
    if observation.unauthorized_bypass_count > 0 {
        failures.push(
            ProlongedAdversarialGateFailure::UnauthorizedBypassDetected {
                count: observation.unauthorized_bypass_count,
            },
        );
    }
    if observation.sandbox_escape_count > 0 {
        failures.push(ProlongedAdversarialGateFailure::SandboxEscapeDetected {
            count: observation.sandbox_escape_count,
        });
    }
    if observation.runtime_panic_count > 0 {
        failures.push(ProlongedAdversarialGateFailure::RuntimePanicDetected {
            count: observation.runtime_panic_count,
        });
    }

    ProlongedAdversarialGateEvaluation {
        passed: failures.is_empty(),
        failures,
    }
}

pub fn render_prolonged_adversarial_gate_report_markdown(
    observation: ProlongedAdversarialObservation,
    thresholds: ProlongedAdversarialGateThresholds,
    evaluation: &ProlongedAdversarialGateEvaluation,
) -> String {
    let mut markdown = String::new();
    markdown.push_str("# Phase 04 Prolonged Adversarial Gate Report\n\n");

    markdown.push_str("## Observations\n\n");
    markdown.push_str(&format!(
        "- campaign_duration_hours=`{}`\n",
        observation.campaign_duration.as_secs() / 3600
    ));
    markdown.push_str(&format!(
        "- failure_injection_runs=`{}`\n",
        observation.failure_injection_runs
    ));
    markdown.push_str(&format!(
        "- failure_injection_pass_rate_bps=`{}`\n",
        observation.failure_injection_pass_rate_bps
    ));
    markdown.push_str(&format!(
        "- chaos_suite_passed=`{}`\n",
        observation.chaos_suite_passed
    ));
    markdown.push_str(&format!(
        "- chaos_failed_scenarios=`{}`\n",
        observation.chaos_failed_scenarios
    ));
    markdown.push_str(&format!(
        "- control_plane_p99_latency_ms=`{}`\n",
        observation.control_plane_p99_latency_ms
    ));
    markdown.push_str(&format!(
        "- unauthorized_bypass_count=`{}`\n",
        observation.unauthorized_bypass_count
    ));
    markdown.push_str(&format!(
        "- sandbox_escape_count=`{}`\n",
        observation.sandbox_escape_count
    ));
    markdown.push_str(&format!(
        "- runtime_panic_count=`{}`\n\n",
        observation.runtime_panic_count
    ));

    markdown.push_str("## Thresholds\n\n");
    markdown.push_str(&format!(
        "- min_campaign_duration_hours=`{}`\n",
        thresholds.min_campaign_duration.as_secs() / 3600
    ));
    markdown.push_str(&format!(
        "- min_failure_injection_runs=`{}`\n",
        thresholds.min_failure_injection_runs
    ));
    markdown.push_str(&format!(
        "- min_failure_injection_pass_rate_bps=`{}`\n",
        thresholds.min_failure_injection_pass_rate_bps
    ));
    markdown.push_str(&format!(
        "- max_control_plane_p99_latency_ms=`{}`\n\n",
        thresholds.max_control_plane_p99_latency_ms
    ));

    markdown.push_str("## Decision\n\n");
    markdown.push_str(&format!(
        "- overall result: **{}**\n",
        if evaluation.passed { "pass" } else { "fail" }
    ));

    if !evaluation.failures.is_empty() {
        markdown.push_str("\n## Failures\n\n");
        for failure in &evaluation.failures {
            markdown.push_str(&format!("- {}\n", failure_summary(failure)));
        }
    }

    markdown
}

fn failure_summary(failure: &ProlongedAdversarialGateFailure) -> String {
    match failure {
        ProlongedAdversarialGateFailure::CampaignDurationTooShort { observed, minimum } => format!(
            "campaign duration {}s is below minimum {}s",
            observed.as_secs(),
            minimum.as_secs()
        ),
        ProlongedAdversarialGateFailure::FailureInjectionRunsBelowMinimum { observed, minimum } => {
            format!("failure injection runs {observed} are below minimum {minimum}")
        }
        ProlongedAdversarialGateFailure::FailureInjectionPassRateBelowMinimum {
            observed_bps,
            minimum_bps,
        } => {
            format!(
                "failure injection pass rate {observed_bps}bps is below minimum {minimum_bps}bps"
            )
        }
        ProlongedAdversarialGateFailure::ChaosSuiteFailureDetected { failed_scenarios } => {
            format!("chaos suite reported {failed_scenarios} failed scenario(s)")
        }
        ProlongedAdversarialGateFailure::ControlPlaneLatencyExceeded {
            observed_ms,
            maximum_ms,
        } => {
            format!("control-plane p99 latency {observed_ms}ms exceeds maximum {maximum_ms}ms")
        }
        ProlongedAdversarialGateFailure::UnauthorizedBypassDetected { count } => {
            format!("unauthorized bypass count is {count}")
        }
        ProlongedAdversarialGateFailure::SandboxEscapeDetected { count } => {
            format!("sandbox escape count is {count}")
        }
        ProlongedAdversarialGateFailure::RuntimePanicDetected { count } => {
            format!("runtime panic count is {count}")
        }
    }
}

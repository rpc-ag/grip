use thiserror::Error;

pub const DEFAULT_LATENCY_P99_MAX_MS: u64 = 200;
pub const DEFAULT_ERROR_RATE_MAX_BPS: u16 = 100;
pub const DEFAULT_SATURATION_MAX_BPS: u16 = 9000;
pub const DEFAULT_COST_MAX_CENTS_PER_MILLION: u32 = 250;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SloGateThresholds {
    pub latency_p99_max_ms: u64,
    pub error_rate_max_bps: u16,
    pub saturation_max_bps: u16,
    pub cost_max_cents_per_million: u32,
}

impl SloGateThresholds {
    pub fn new(
        latency_p99_max_ms: u64,
        error_rate_max_bps: u16,
        saturation_max_bps: u16,
        cost_max_cents_per_million: u32,
    ) -> Result<Self, SloGateAutomationError> {
        if latency_p99_max_ms == 0 {
            return Err(SloGateAutomationError::InvalidLatencyThreshold);
        }
        if error_rate_max_bps == 0 {
            return Err(SloGateAutomationError::InvalidErrorRateThreshold);
        }
        if saturation_max_bps == 0 || saturation_max_bps > 10_000 {
            return Err(SloGateAutomationError::InvalidSaturationThreshold);
        }
        if cost_max_cents_per_million == 0 {
            return Err(SloGateAutomationError::InvalidCostThreshold);
        }

        Ok(Self {
            latency_p99_max_ms,
            error_rate_max_bps,
            saturation_max_bps,
            cost_max_cents_per_million,
        })
    }
}

impl Default for SloGateThresholds {
    fn default() -> Self {
        Self {
            latency_p99_max_ms: DEFAULT_LATENCY_P99_MAX_MS,
            error_rate_max_bps: DEFAULT_ERROR_RATE_MAX_BPS,
            saturation_max_bps: DEFAULT_SATURATION_MAX_BPS,
            cost_max_cents_per_million: DEFAULT_COST_MAX_CENTS_PER_MILLION,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SloGateSnapshot {
    pub latency_p99_ms: u64,
    pub error_rate_bps: u16,
    pub saturation_bps: u16,
    pub cost_cents_per_million: u32,
}

impl SloGateSnapshot {
    pub fn new(
        latency_p99_ms: u64,
        error_rate_bps: u16,
        saturation_bps: u16,
        cost_cents_per_million: u32,
    ) -> Result<Self, SloGateAutomationError> {
        if latency_p99_ms == 0 {
            return Err(SloGateAutomationError::InvalidLatencyObserved);
        }
        if saturation_bps > 10_000 {
            return Err(SloGateAutomationError::InvalidSaturationObserved);
        }
        Ok(Self {
            latency_p99_ms,
            error_rate_bps,
            saturation_bps,
            cost_cents_per_million,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SloGateDimension {
    Latency,
    ErrorRate,
    Saturation,
    Cost,
}

impl SloGateDimension {
    pub fn label(self) -> &'static str {
        match self {
            Self::Latency => "latency_p99_ms",
            Self::ErrorRate => "error_rate_bps",
            Self::Saturation => "saturation_bps",
            Self::Cost => "cost_cents_per_million",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SloGateResult {
    pub dimension: SloGateDimension,
    pub observed: u64,
    pub limit: u64,
    pub passed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SloGateEvaluation {
    pub passed: bool,
    pub results: Vec<SloGateResult>,
}

impl SloGateEvaluation {
    pub fn failed_dimensions(&self) -> Vec<SloGateDimension> {
        self.results
            .iter()
            .filter_map(|result| (!result.passed).then_some(result.dimension))
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SloGateAutomationError {
    #[error("latency threshold must be greater than zero")]
    InvalidLatencyThreshold,
    #[error("error-rate threshold must be greater than zero")]
    InvalidErrorRateThreshold,
    #[error("saturation threshold must be in range 1..=10000 bps")]
    InvalidSaturationThreshold,
    #[error("cost threshold must be greater than zero")]
    InvalidCostThreshold,
    #[error("observed latency must be greater than zero")]
    InvalidLatencyObserved,
    #[error("observed saturation must be in range 0..=10000 bps")]
    InvalidSaturationObserved,
}

pub fn evaluate_slo_gates(
    snapshot: SloGateSnapshot,
    thresholds: SloGateThresholds,
) -> SloGateEvaluation {
    let results = vec![
        dimension_result(
            SloGateDimension::Latency,
            snapshot.latency_p99_ms,
            thresholds.latency_p99_max_ms,
        ),
        dimension_result(
            SloGateDimension::ErrorRate,
            u64::from(snapshot.error_rate_bps),
            u64::from(thresholds.error_rate_max_bps),
        ),
        dimension_result(
            SloGateDimension::Saturation,
            u64::from(snapshot.saturation_bps),
            u64::from(thresholds.saturation_max_bps),
        ),
        dimension_result(
            SloGateDimension::Cost,
            u64::from(snapshot.cost_cents_per_million),
            u64::from(thresholds.cost_max_cents_per_million),
        ),
    ];
    let passed = results.iter().all(|result| result.passed);

    SloGateEvaluation { passed, results }
}

pub fn render_slo_report_markdown(
    snapshot: SloGateSnapshot,
    thresholds: SloGateThresholds,
    evaluation: &SloGateEvaluation,
) -> String {
    let mut markdown = String::new();
    markdown.push_str("# Phase 04 SLO Gate Report\n\n");
    markdown.push_str("| Gate | Observed | Threshold | Status |\n");
    markdown.push_str("| --- | ---: | ---: | --- |\n");
    for result in &evaluation.results {
        let status = if result.passed { "pass" } else { "fail" };
        markdown.push_str(&format!(
            "| `{}` | `{}` | `{}` | {} |\n",
            result.dimension.label(),
            result.observed,
            result.limit,
            status
        ));
    }
    markdown.push('\n');
    markdown.push_str("## Snapshot\n\n");
    markdown.push_str(&format!(
        "- `latency_p99_ms`: `{}`\n- `error_rate_bps`: `{}`\n- `saturation_bps`: `{}`\n- `cost_cents_per_million`: `{}`\n\n",
        snapshot.latency_p99_ms,
        snapshot.error_rate_bps,
        snapshot.saturation_bps,
        snapshot.cost_cents_per_million
    ));
    markdown.push_str("## Thresholds\n\n");
    markdown.push_str(&format!(
        "- `latency_p99_max_ms`: `{}`\n- `error_rate_max_bps`: `{}`\n- `saturation_max_bps`: `{}`\n- `cost_max_cents_per_million`: `{}`\n\n",
        thresholds.latency_p99_max_ms,
        thresholds.error_rate_max_bps,
        thresholds.saturation_max_bps,
        thresholds.cost_max_cents_per_million
    ));
    markdown.push_str(&format!(
        "## Decision\n\n- overall result: **{}**\n",
        if evaluation.passed { "pass" } else { "fail" }
    ));
    markdown
}

fn dimension_result(dimension: SloGateDimension, observed: u64, limit: u64) -> SloGateResult {
    SloGateResult {
        dimension,
        observed,
        limit,
        passed: observed <= limit,
    }
}

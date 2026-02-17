use std::collections::HashSet;
use std::fmt::{self, Display};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum IsolationPoolKind {
    Io,
    Blocking,
    Introspection,
    PluginPolicy,
}

impl IsolationPoolKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Io => "io",
            Self::Blocking => "blocking",
            Self::Introspection => "introspection",
            Self::PluginPolicy => "plugin_policy",
        }
    }

    pub fn overload_signal_code(self) -> &'static str {
        match self {
            Self::Io => "grip::runtime::pool_io_overloaded",
            Self::Blocking => "grip::runtime::pool_blocking_overloaded",
            Self::Introspection => "grip::runtime::pool_introspection_overloaded",
            Self::PluginPolicy => "grip::runtime::pool_plugin_policy_overloaded",
        }
    }
}

impl Display for IsolationPoolKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IsolationPoolSaturationConfig {
    pub warning_bps: u16,
    pub overload_bps: u16,
}

impl Default for IsolationPoolSaturationConfig {
    fn default() -> Self {
        Self {
            warning_bps: 9000,
            overload_bps: 9500,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IsolationPoolTelemetry {
    pub kind: IsolationPoolKind,
    pub active_tasks: u32,
    pub queued_tasks: u32,
    pub active_capacity: u32,
    pub queue_capacity: u32,
}

impl IsolationPoolTelemetry {
    pub fn new(
        kind: IsolationPoolKind,
        active_tasks: u32,
        queued_tasks: u32,
        active_capacity: u32,
        queue_capacity: u32,
    ) -> Result<Self, IsolationPoolError> {
        if active_capacity == 0 {
            return Err(IsolationPoolError::ZeroCapacity {
                kind,
                field: "active_capacity",
            });
        }
        if queue_capacity == 0 {
            return Err(IsolationPoolError::ZeroCapacity {
                kind,
                field: "queue_capacity",
            });
        }
        Ok(Self {
            kind,
            active_tasks,
            queued_tasks,
            active_capacity,
            queue_capacity,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IsolationPoolLevel {
    Healthy,
    Warning,
    Overloaded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IsolationPoolSignal {
    pub kind: IsolationPoolKind,
    pub level: IsolationPoolLevel,
    pub utilization_bps: u16,
}

impl IsolationPoolSignal {
    pub fn overload_signal_code(self) -> Option<&'static str> {
        match self.level {
            IsolationPoolLevel::Healthy | IsolationPoolLevel::Warning => None,
            IsolationPoolLevel::Overloaded => Some(self.kind.overload_signal_code()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IsolationPoolSet {
    config: IsolationPoolSaturationConfig,
}

impl IsolationPoolSet {
    pub fn new(config: IsolationPoolSaturationConfig) -> Result<Self, IsolationPoolError> {
        validate_config(config)?;
        Ok(Self { config })
    }

    pub fn evaluate(
        self,
        telemetry: &[IsolationPoolTelemetry],
    ) -> Result<IsolationPoolSetReport, IsolationPoolError> {
        validate_pool_set(telemetry)?;
        let signals = evaluate_isolation_pool_saturation(telemetry, self.config)?;
        let warning_count = signals
            .iter()
            .filter(|signal| signal.level == IsolationPoolLevel::Warning)
            .count();
        let overload_count = signals
            .iter()
            .filter(|signal| signal.level == IsolationPoolLevel::Overloaded)
            .count();
        Ok(IsolationPoolSetReport {
            signals,
            warning_count,
            overload_count,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IsolationPoolSetReport {
    pub signals: Vec<IsolationPoolSignal>,
    pub warning_count: usize,
    pub overload_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum IsolationPoolError {
    #[error("{field} must be in 1..=10000 bps (observed {observed})")]
    InvalidThresholdBps { field: &'static str, observed: u16 },
    #[error("overload_bps must be greater than warning_bps")]
    InvalidThresholdOrdering,
    #[error("pool `{kind}` has zero {field}")]
    ZeroCapacity {
        kind: IsolationPoolKind,
        field: &'static str,
    },
    #[error("pool telemetry is missing required pool `{kind}`")]
    MissingKind { kind: IsolationPoolKind },
    #[error("pool telemetry includes duplicate pool `{kind}`")]
    DuplicateKind { kind: IsolationPoolKind },
}

pub fn evaluate_isolation_pool_saturation(
    telemetry: &[IsolationPoolTelemetry],
    config: IsolationPoolSaturationConfig,
) -> Result<Vec<IsolationPoolSignal>, IsolationPoolError> {
    validate_config(config)?;

    let mut signals = Vec::with_capacity(telemetry.len());
    for sample in telemetry {
        if sample.active_capacity == 0 {
            return Err(IsolationPoolError::ZeroCapacity {
                kind: sample.kind,
                field: "active_capacity",
            });
        }
        if sample.queue_capacity == 0 {
            return Err(IsolationPoolError::ZeroCapacity {
                kind: sample.kind,
                field: "queue_capacity",
            });
        }

        let active_bps = to_bps(sample.active_tasks, sample.active_capacity);
        let queue_bps = to_bps(sample.queued_tasks, sample.queue_capacity);
        let utilization_bps = active_bps.max(queue_bps);

        let level = if utilization_bps > config.overload_bps {
            IsolationPoolLevel::Overloaded
        } else if utilization_bps > config.warning_bps {
            IsolationPoolLevel::Warning
        } else {
            IsolationPoolLevel::Healthy
        };

        signals.push(IsolationPoolSignal {
            kind: sample.kind,
            level,
            utilization_bps,
        });
    }

    signals.sort_by_key(|signal| signal.kind);
    Ok(signals)
}

fn validate_config(config: IsolationPoolSaturationConfig) -> Result<(), IsolationPoolError> {
    if config.warning_bps == 0 || config.warning_bps > 10_000 {
        return Err(IsolationPoolError::InvalidThresholdBps {
            field: "warning_bps",
            observed: config.warning_bps,
        });
    }
    if config.overload_bps == 0 || config.overload_bps > 10_000 {
        return Err(IsolationPoolError::InvalidThresholdBps {
            field: "overload_bps",
            observed: config.overload_bps,
        });
    }
    if config.overload_bps <= config.warning_bps {
        return Err(IsolationPoolError::InvalidThresholdOrdering);
    }
    Ok(())
}

fn validate_pool_set(telemetry: &[IsolationPoolTelemetry]) -> Result<(), IsolationPoolError> {
    let mut seen = HashSet::with_capacity(telemetry.len());
    for sample in telemetry {
        if !seen.insert(sample.kind) {
            return Err(IsolationPoolError::DuplicateKind { kind: sample.kind });
        }
    }
    for expected in [
        IsolationPoolKind::Io,
        IsolationPoolKind::Blocking,
        IsolationPoolKind::Introspection,
        IsolationPoolKind::PluginPolicy,
    ] {
        if !seen.contains(&expected) {
            return Err(IsolationPoolError::MissingKind { kind: expected });
        }
    }
    Ok(())
}

fn to_bps(used: u32, capacity: u32) -> u16 {
    let raw = u64::from(used)
        .saturating_mul(10_000)
        .saturating_div(u64::from(capacity));
    raw.min(u64::from(u16::MAX)) as u16
}

#[cfg(test)]
mod tests {
    use super::{
        evaluate_isolation_pool_saturation, IsolationPoolError, IsolationPoolKind,
        IsolationPoolLevel, IsolationPoolSaturationConfig, IsolationPoolSet,
        IsolationPoolTelemetry,
    };

    #[test]
    fn saturation_detection_reports_warning_and_overloaded_levels() {
        let telemetry = [
            IsolationPoolTelemetry::new(IsolationPoolKind::Io, 92, 0, 100, 10)
                .expect("valid io telemetry"),
            IsolationPoolTelemetry::new(IsolationPoolKind::Blocking, 50, 0, 100, 10)
                .expect("valid blocking telemetry"),
            IsolationPoolTelemetry::new(IsolationPoolKind::Introspection, 96, 0, 100, 10)
                .expect("valid introspection telemetry"),
            IsolationPoolTelemetry::new(IsolationPoolKind::PluginPolicy, 10, 9, 100, 9)
                .expect("valid plugin telemetry"),
        ];
        let signals = evaluate_isolation_pool_saturation(
            &telemetry,
            IsolationPoolSaturationConfig::default(),
        )
        .expect("default config should be valid");

        assert_eq!(signals.len(), 4);
        assert_eq!(signals[0].kind, IsolationPoolKind::Io);
        assert_eq!(signals[0].level, IsolationPoolLevel::Warning);
        assert_eq!(signals[1].kind, IsolationPoolKind::Blocking);
        assert_eq!(signals[1].level, IsolationPoolLevel::Healthy);
        assert_eq!(signals[2].kind, IsolationPoolKind::Introspection);
        assert_eq!(signals[2].level, IsolationPoolLevel::Overloaded);
        assert_eq!(signals[3].kind, IsolationPoolKind::PluginPolicy);
        assert_eq!(signals[3].level, IsolationPoolLevel::Overloaded);
        assert_eq!(
            signals[3].overload_signal_code(),
            Some("grip::runtime::pool_plugin_policy_overloaded")
        );
    }

    #[test]
    fn telemetry_rejects_zero_capacity() {
        let err = IsolationPoolTelemetry::new(IsolationPoolKind::Io, 1, 0, 0, 1)
            .expect_err("zero active capacity must fail");
        assert_eq!(
            err,
            IsolationPoolError::ZeroCapacity {
                kind: IsolationPoolKind::Io,
                field: "active_capacity",
            }
        );
    }

    #[test]
    fn config_rejects_invalid_threshold_ordering() {
        let telemetry = [
            IsolationPoolTelemetry::new(IsolationPoolKind::Io, 90, 0, 100, 10)
                .expect("valid telemetry"),
        ];
        let err = evaluate_isolation_pool_saturation(
            &telemetry,
            IsolationPoolSaturationConfig {
                warning_bps: 9500,
                overload_bps: 9500,
            },
        )
        .expect_err("overload threshold must be above warning threshold");
        assert_eq!(err, IsolationPoolError::InvalidThresholdOrdering);
    }

    #[test]
    fn pool_set_requires_all_pool_kinds() {
        let set = IsolationPoolSet::new(IsolationPoolSaturationConfig::default())
            .expect("default config should be valid");
        let telemetry = [
            IsolationPoolTelemetry::new(IsolationPoolKind::Io, 1, 0, 10, 10)
                .expect("valid telemetry"),
            IsolationPoolTelemetry::new(IsolationPoolKind::Blocking, 1, 0, 10, 10)
                .expect("valid telemetry"),
            IsolationPoolTelemetry::new(IsolationPoolKind::Introspection, 1, 0, 10, 10)
                .expect("valid telemetry"),
        ];
        let err = set
            .evaluate(&telemetry)
            .expect_err("missing pool kind must fail");
        assert_eq!(
            err,
            IsolationPoolError::MissingKind {
                kind: IsolationPoolKind::PluginPolicy
            }
        );
    }

    #[test]
    fn pool_set_rejects_duplicate_pool_kind() {
        let set = IsolationPoolSet::new(IsolationPoolSaturationConfig::default())
            .expect("default config should be valid");
        let telemetry = [
            IsolationPoolTelemetry::new(IsolationPoolKind::Io, 1, 0, 10, 10)
                .expect("valid telemetry"),
            IsolationPoolTelemetry::new(IsolationPoolKind::Blocking, 1, 0, 10, 10)
                .expect("valid telemetry"),
            IsolationPoolTelemetry::new(IsolationPoolKind::Introspection, 1, 0, 10, 10)
                .expect("valid telemetry"),
            IsolationPoolTelemetry::new(IsolationPoolKind::Io, 1, 0, 10, 10)
                .expect("valid telemetry"),
        ];
        let err = set
            .evaluate(&telemetry)
            .expect_err("duplicate pool kind must fail");
        assert_eq!(
            err,
            IsolationPoolError::DuplicateKind {
                kind: IsolationPoolKind::Io
            }
        );
    }

    #[test]
    fn pool_set_report_counts_warning_and_overloaded_levels() {
        let set = IsolationPoolSet::new(IsolationPoolSaturationConfig::default())
            .expect("default config should be valid");
        let telemetry = [
            IsolationPoolTelemetry::new(IsolationPoolKind::Io, 92, 0, 100, 10)
                .expect("valid telemetry"),
            IsolationPoolTelemetry::new(IsolationPoolKind::Blocking, 50, 0, 100, 10)
                .expect("valid telemetry"),
            IsolationPoolTelemetry::new(IsolationPoolKind::Introspection, 96, 0, 100, 10)
                .expect("valid telemetry"),
            IsolationPoolTelemetry::new(IsolationPoolKind::PluginPolicy, 10, 9, 100, 9)
                .expect("valid telemetry"),
        ];
        let report = set
            .evaluate(&telemetry)
            .expect("telemetry set should evaluate");
        assert_eq!(report.warning_count, 1);
        assert_eq!(report.overload_count, 2);
        assert_eq!(report.signals.len(), 4);
    }
}

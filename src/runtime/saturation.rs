use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SaturationGuardrailConfig {
    pub warning_threshold_pct: u8,
    pub warning_sustain_secs: u64,
    pub degraded_threshold_pct: u8,
    pub degraded_sustain_secs: u64,
}

impl Default for SaturationGuardrailConfig {
    fn default() -> Self {
        Self {
            warning_threshold_pct: 90,
            warning_sustain_secs: 30,
            degraded_threshold_pct: 95,
            degraded_sustain_secs: 60,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SaturationSample {
    pub queue_utilization_pct: u8,
    pub interval_secs: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaturationLevel {
    Normal,
    Warning,
    Degraded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SaturationError {
    #[error("{field} must be in range 1..=100 (observed {observed})")]
    InvalidThresholdPercent { field: &'static str, observed: u8 },
    #[error("{field} must be greater than zero")]
    ZeroSustainDuration { field: &'static str },
    #[error("degraded threshold must be greater than warning threshold")]
    InvalidThresholdOrdering,
    #[error("sample queue_utilization_pct must be in range 0..=100 (observed {observed})")]
    InvalidSampleUtilization { observed: u8 },
    #[error("sample interval_secs must be greater than zero")]
    ZeroSampleInterval,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueueSaturationGuardrail {
    config: SaturationGuardrailConfig,
    warning_streak_secs: u64,
    degraded_streak_secs: u64,
    level: SaturationLevel,
}

impl QueueSaturationGuardrail {
    pub fn new(config: SaturationGuardrailConfig) -> Result<Self, SaturationError> {
        validate_guardrail_config(config)?;
        Ok(Self {
            config,
            warning_streak_secs: 0,
            degraded_streak_secs: 0,
            level: SaturationLevel::Normal,
        })
    }

    pub fn config(&self) -> SaturationGuardrailConfig {
        self.config
    }

    pub fn level(&self) -> SaturationLevel {
        self.level
    }

    pub fn warning_streak_secs(&self) -> u64 {
        self.warning_streak_secs
    }

    pub fn degraded_streak_secs(&self) -> u64 {
        self.degraded_streak_secs
    }

    pub fn record(&mut self, sample: SaturationSample) -> Result<SaturationLevel, SaturationError> {
        validate_sample(sample)?;

        if sample.queue_utilization_pct > self.config.degraded_threshold_pct {
            self.warning_streak_secs = self
                .warning_streak_secs
                .saturating_add(sample.interval_secs);
            self.degraded_streak_secs = self
                .degraded_streak_secs
                .saturating_add(sample.interval_secs);
        } else if sample.queue_utilization_pct > self.config.warning_threshold_pct {
            self.warning_streak_secs = self
                .warning_streak_secs
                .saturating_add(sample.interval_secs);
            self.degraded_streak_secs = 0;
        } else {
            self.warning_streak_secs = 0;
            self.degraded_streak_secs = 0;
        }

        self.level = if self.degraded_streak_secs >= self.config.degraded_sustain_secs {
            SaturationLevel::Degraded
        } else if self.warning_streak_secs >= self.config.warning_sustain_secs {
            SaturationLevel::Warning
        } else {
            SaturationLevel::Normal
        };

        Ok(self.level)
    }
}

fn validate_guardrail_config(config: SaturationGuardrailConfig) -> Result<(), SaturationError> {
    if config.warning_threshold_pct == 0 || config.warning_threshold_pct > 100 {
        return Err(SaturationError::InvalidThresholdPercent {
            field: "warning_threshold_pct",
            observed: config.warning_threshold_pct,
        });
    }
    if config.degraded_threshold_pct == 0 || config.degraded_threshold_pct > 100 {
        return Err(SaturationError::InvalidThresholdPercent {
            field: "degraded_threshold_pct",
            observed: config.degraded_threshold_pct,
        });
    }
    if config.warning_sustain_secs == 0 {
        return Err(SaturationError::ZeroSustainDuration {
            field: "warning_sustain_secs",
        });
    }
    if config.degraded_sustain_secs == 0 {
        return Err(SaturationError::ZeroSustainDuration {
            field: "degraded_sustain_secs",
        });
    }
    if config.degraded_threshold_pct <= config.warning_threshold_pct {
        return Err(SaturationError::InvalidThresholdOrdering);
    }
    Ok(())
}

fn validate_sample(sample: SaturationSample) -> Result<(), SaturationError> {
    if sample.queue_utilization_pct > 100 {
        return Err(SaturationError::InvalidSampleUtilization {
            observed: sample.queue_utilization_pct,
        });
    }
    if sample.interval_secs == 0 {
        return Err(SaturationError::ZeroSampleInterval);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        QueueSaturationGuardrail, SaturationError, SaturationGuardrailConfig, SaturationLevel,
        SaturationSample,
    };

    #[test]
    fn default_guardrail_matches_cto_thresholds() {
        let config = SaturationGuardrailConfig::default();
        assert_eq!(config.warning_threshold_pct, 90);
        assert_eq!(config.warning_sustain_secs, 30);
        assert_eq!(config.degraded_threshold_pct, 95);
        assert_eq!(config.degraded_sustain_secs, 60);
    }

    #[test]
    fn warning_signal_requires_more_than_ninety_percent() {
        let mut guardrail = QueueSaturationGuardrail::new(SaturationGuardrailConfig::default())
            .expect("default config should be valid");

        for _ in 0..60 {
            let level = guardrail
                .record(SaturationSample {
                    queue_utilization_pct: 90,
                    interval_secs: 1,
                })
                .expect("sample should be valid");
            assert_eq!(level, SaturationLevel::Normal);
        }

        for second in 1..=30 {
            let level = guardrail
                .record(SaturationSample {
                    queue_utilization_pct: 91,
                    interval_secs: 1,
                })
                .expect("sample should be valid");
            if second < 30 {
                assert_eq!(level, SaturationLevel::Normal);
            } else {
                assert_eq!(level, SaturationLevel::Warning);
            }
        }
    }

    #[test]
    fn degraded_signal_requires_sixty_seconds_above_ninety_five_percent() {
        let mut guardrail = QueueSaturationGuardrail::new(SaturationGuardrailConfig::default())
            .expect("default config should be valid");

        for second in 1..=60 {
            let level = guardrail
                .record(SaturationSample {
                    queue_utilization_pct: 96,
                    interval_secs: 1,
                })
                .expect("sample should be valid");
            if second < 30 {
                assert_eq!(level, SaturationLevel::Normal);
            } else if second < 60 {
                assert_eq!(level, SaturationLevel::Warning);
            } else {
                assert_eq!(level, SaturationLevel::Degraded);
            }
        }
    }

    #[test]
    fn guardrail_resets_after_pressure_clears() {
        let mut guardrail = QueueSaturationGuardrail::new(SaturationGuardrailConfig::default())
            .expect("default config should be valid");

        for _ in 0..30 {
            guardrail
                .record(SaturationSample {
                    queue_utilization_pct: 91,
                    interval_secs: 1,
                })
                .expect("sample should be valid");
        }
        assert_eq!(guardrail.level(), SaturationLevel::Warning);

        let level = guardrail
            .record(SaturationSample {
                queue_utilization_pct: 30,
                interval_secs: 1,
            })
            .expect("clear sample should be valid");

        assert_eq!(level, SaturationLevel::Normal);
        assert_eq!(guardrail.warning_streak_secs(), 0);
        assert_eq!(guardrail.degraded_streak_secs(), 0);
    }

    #[test]
    fn invalid_config_rejects_degraded_threshold_not_above_warning() {
        let err = QueueSaturationGuardrail::new(SaturationGuardrailConfig {
            warning_threshold_pct: 90,
            warning_sustain_secs: 30,
            degraded_threshold_pct: 90,
            degraded_sustain_secs: 60,
        })
        .expect_err("degraded threshold must be above warning threshold");
        assert_eq!(err, SaturationError::InvalidThresholdOrdering);
    }
}

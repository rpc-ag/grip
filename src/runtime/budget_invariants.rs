use crate::runtime::budget::{ResourceBudgetConfig, ResourceBudgetError};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum BudgetInvariant {
    Sessions,
    Streams,
    MemoryBytes,
    FileDescriptors,
}

impl BudgetInvariant {
    pub fn metric_name(self) -> &'static str {
        match self {
            Self::Sessions => "grip_runtime_budget_sessions_utilization_bps",
            Self::Streams => "grip_runtime_budget_streams_utilization_bps",
            Self::MemoryBytes => "grip_runtime_budget_memory_utilization_bps",
            Self::FileDescriptors => "grip_runtime_budget_fd_utilization_bps",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BudgetInvariantLimits {
    pub max_sessions: u32,
    pub max_streams: u64,
    pub memory_budget_bytes: u64,
    pub fd_budget: u32,
}

impl BudgetInvariantLimits {
    pub fn from_resource_budget(config: ResourceBudgetConfig) -> Result<Self, ResourceBudgetError> {
        config.validate()?;
        let max_streams = u64::from(config.max_sessions)
            .checked_mul(u64::from(config.max_streams_per_session))
            .ok_or(ResourceBudgetError::StreamBudgetOverflow)?;
        Ok(Self {
            max_sessions: config.max_sessions,
            max_streams,
            memory_budget_bytes: config.memory_budget_bytes,
            fd_budget: config.fd_budget,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BudgetInvariantObserved {
    pub sessions: u32,
    pub streams: u64,
    pub memory_bytes: u64,
    pub fd_count: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BudgetInvariantLevel {
    WithinLimit,
    Exceeded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BudgetInvariantSignal {
    pub invariant: BudgetInvariant,
    pub level: BudgetInvariantLevel,
    pub observed: u64,
    pub limit: u64,
    pub utilization_bps: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum BudgetInvariantError {
    #[error("budget invariant `{invariant:?}` exceeded: observed={observed} limit={limit}")]
    Exceeded {
        invariant: BudgetInvariant,
        observed: u64,
        limit: u64,
    },
}

pub fn evaluate_budget_invariants(
    limits: BudgetInvariantLimits,
    observed: BudgetInvariantObserved,
) -> [BudgetInvariantSignal; 4] {
    [
        build_signal(
            BudgetInvariant::Sessions,
            u64::from(observed.sessions),
            u64::from(limits.max_sessions),
        ),
        build_signal(
            BudgetInvariant::Streams,
            observed.streams,
            limits.max_streams,
        ),
        build_signal(
            BudgetInvariant::MemoryBytes,
            observed.memory_bytes,
            limits.memory_budget_bytes,
        ),
        build_signal(
            BudgetInvariant::FileDescriptors,
            u64::from(observed.fd_count),
            u64::from(limits.fd_budget),
        ),
    ]
}

pub fn assert_budget_invariants(
    limits: BudgetInvariantLimits,
    observed: BudgetInvariantObserved,
) -> Result<[BudgetInvariantSignal; 4], BudgetInvariantError> {
    let signals = evaluate_budget_invariants(limits, observed);
    for signal in signals {
        if signal.level == BudgetInvariantLevel::Exceeded {
            return Err(BudgetInvariantError::Exceeded {
                invariant: signal.invariant,
                observed: signal.observed,
                limit: signal.limit,
            });
        }
    }
    Ok(signals)
}

fn build_signal(invariant: BudgetInvariant, observed: u64, limit: u64) -> BudgetInvariantSignal {
    let level = if observed > limit {
        BudgetInvariantLevel::Exceeded
    } else {
        BudgetInvariantLevel::WithinLimit
    };
    BudgetInvariantSignal {
        invariant,
        level,
        observed,
        limit,
        utilization_bps: to_bps(observed, limit),
    }
}

fn to_bps(observed: u64, limit: u64) -> u16 {
    if limit == 0 {
        return u16::MAX;
    }
    observed
        .saturating_mul(10_000)
        .saturating_div(limit)
        .min(u64::from(u16::MAX)) as u16
}

#[cfg(test)]
mod tests {
    use super::{
        assert_budget_invariants, evaluate_budget_invariants, BudgetInvariant,
        BudgetInvariantError, BudgetInvariantLevel, BudgetInvariantLimits, BudgetInvariantObserved,
    };
    use crate::runtime::budget::ResourceBudgetConfig;

    #[test]
    fn limits_from_resource_budget_derive_expected_stream_ceiling() {
        let limits = BudgetInvariantLimits::from_resource_budget(ResourceBudgetConfig::default())
            .expect("default budget should map to invariant limits");
        assert_eq!(limits.max_sessions, 1024);
        assert_eq!(limits.max_streams, 1024 * 32);
        assert_eq!(limits.memory_budget_bytes, 512 * 1024 * 1024);
        assert_eq!(limits.fd_budget, 4096);
    }

    #[test]
    fn evaluate_budget_invariants_reports_within_limit_and_metric_keys() {
        let signals = evaluate_budget_invariants(
            BudgetInvariantLimits {
                max_sessions: 100,
                max_streams: 200,
                memory_budget_bytes: 1_000,
                fd_budget: 400,
            },
            BudgetInvariantObserved {
                sessions: 50,
                streams: 100,
                memory_bytes: 700,
                fd_count: 300,
            },
        );

        assert_eq!(
            signals[0].invariant.metric_name(),
            "grip_runtime_budget_sessions_utilization_bps"
        );
        assert_eq!(
            signals[1].invariant.metric_name(),
            "grip_runtime_budget_streams_utilization_bps"
        );
        assert_eq!(
            signals[2].invariant.metric_name(),
            "grip_runtime_budget_memory_utilization_bps"
        );
        assert_eq!(
            signals[3].invariant.metric_name(),
            "grip_runtime_budget_fd_utilization_bps"
        );

        for signal in signals {
            assert_eq!(signal.level, BudgetInvariantLevel::WithinLimit);
            assert!(signal.utilization_bps <= 10_000);
        }
    }

    #[test]
    fn assert_budget_invariants_rejects_first_exceeded_invariant() {
        let err = assert_budget_invariants(
            BudgetInvariantLimits {
                max_sessions: 10,
                max_streams: 20,
                memory_budget_bytes: 500,
                fd_budget: 100,
            },
            BudgetInvariantObserved {
                sessions: 11,
                streams: 10,
                memory_bytes: 100,
                fd_count: 10,
            },
        )
        .expect_err("session ceiling breach should be rejected");

        assert_eq!(
            err,
            BudgetInvariantError::Exceeded {
                invariant: BudgetInvariant::Sessions,
                observed: 11,
                limit: 10,
            }
        );
    }
}

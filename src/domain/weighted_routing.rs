use crate::domain::region_registry::{RegionHealthStatus, RegionId, RegionRoutingEntry};
use std::collections::HashMap;
use std::time::Duration;
use thiserror::Error;

pub const DEFAULT_BROWNOUT_DEGRADED_WEIGHT_PERCENT: u8 = 25;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FailoverTier(u8);

impl FailoverTier {
    pub fn new(value: u8) -> Result<Self, WeightedRoutingError> {
        if value == 0 {
            return Err(WeightedRoutingError::InvalidFailoverTier);
        }
        Ok(Self(value))
    }

    pub fn value(self) -> u8 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeightedRoutePolicy {
    pub tier: FailoverTier,
    pub weight: u32,
}

impl WeightedRoutePolicy {
    pub fn new(tier: FailoverTier, weight: u32) -> Result<Self, WeightedRoutingError> {
        if weight == 0 {
            return Err(WeightedRoutingError::InvalidRouteWeight);
        }
        Ok(Self { tier, weight })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BrownoutConfig {
    pub degraded_weight_percent: u8,
}

impl BrownoutConfig {
    pub fn new(degraded_weight_percent: u8) -> Result<Self, WeightedRoutingError> {
        if !(1..=100).contains(&degraded_weight_percent) {
            return Err(WeightedRoutingError::InvalidBrownoutPercent);
        }
        Ok(Self {
            degraded_weight_percent,
        })
    }
}

impl Default for BrownoutConfig {
    fn default() -> Self {
        Self {
            degraded_weight_percent: DEFAULT_BROWNOUT_DEGRADED_WEIGHT_PERCENT,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrownoutMode {
    Disabled,
    Enabled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoutingReasonCode {
    WeightedPrimary,
    FailoverTierEscalation,
    BrownoutHealthyPreference,
    BrownoutDegradedFallback,
    NoEligibleRegion,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeightedRoutingDecision {
    pub selected_region_id: Option<RegionId>,
    pub selected_tier: Option<FailoverTier>,
    pub effective_weight: Option<u32>,
    pub reason_code: RoutingReasonCode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum WeightedRoutingError {
    #[error("stale health cutoff must be non-zero")]
    InvalidStaleHealthCutoff,
    #[error("failover tier must be >= 1")]
    InvalidFailoverTier,
    #[error("route weight must be >= 1")]
    InvalidRouteWeight,
    #[error("brownout degraded weight percent must be between 1 and 100")]
    InvalidBrownoutPercent,
}

#[derive(Debug, Clone)]
pub struct WeightedRoutingStrategy {
    stale_health_cutoff: Duration,
    brownout: BrownoutConfig,
    policies: HashMap<RegionId, WeightedRoutePolicy>,
}

impl WeightedRoutingStrategy {
    pub fn new(stale_health_cutoff: Duration) -> Result<Self, WeightedRoutingError> {
        if stale_health_cutoff.is_zero() {
            return Err(WeightedRoutingError::InvalidStaleHealthCutoff);
        }
        Ok(Self {
            stale_health_cutoff,
            brownout: BrownoutConfig::default(),
            policies: HashMap::new(),
        })
    }

    pub fn with_brownout_config(
        stale_health_cutoff: Duration,
        brownout: BrownoutConfig,
    ) -> Result<Self, WeightedRoutingError> {
        if stale_health_cutoff.is_zero() {
            return Err(WeightedRoutingError::InvalidStaleHealthCutoff);
        }
        Ok(Self {
            stale_health_cutoff,
            brownout,
            policies: HashMap::new(),
        })
    }

    pub fn set_route_policy(
        &mut self,
        region_id: RegionId,
        policy: WeightedRoutePolicy,
    ) -> Option<WeightedRoutePolicy> {
        self.policies.insert(region_id, policy)
    }

    pub fn choose_region(
        &self,
        health_entries: &[RegionRoutingEntry],
        mode: BrownoutMode,
    ) -> WeightedRoutingDecision {
        let mut best: Option<(RegionId, FailoverTier, u32, RegionHealthStatus)> = None;

        for entry in health_entries {
            if entry.age > self.stale_health_cutoff {
                continue;
            }

            let Some(policy) = self.policies.get(&entry.region_id) else {
                continue;
            };

            if matches!(entry.status, RegionHealthStatus::Unhealthy) {
                continue;
            }

            let effective_weight = self.effective_weight(policy.weight, entry.status, mode);
            if effective_weight == 0 {
                continue;
            }

            match &best {
                None => {
                    best = Some((
                        entry.region_id.clone(),
                        policy.tier,
                        effective_weight,
                        entry.status,
                    ));
                }
                Some((best_region_id, best_tier, best_weight, _)) => {
                    let should_replace = policy.tier < *best_tier
                        || (policy.tier == *best_tier && effective_weight > *best_weight)
                        || (policy.tier == *best_tier
                            && effective_weight == *best_weight
                            && entry.region_id.as_str() < best_region_id.as_str());
                    if should_replace {
                        best = Some((
                            entry.region_id.clone(),
                            policy.tier,
                            effective_weight,
                            entry.status,
                        ));
                    }
                }
            }
        }

        let Some((region_id, tier, weight, status)) = best else {
            return WeightedRoutingDecision {
                selected_region_id: None,
                selected_tier: None,
                effective_weight: None,
                reason_code: RoutingReasonCode::NoEligibleRegion,
            };
        };

        let reason_code = if tier.value() > 1 {
            RoutingReasonCode::FailoverTierEscalation
        } else if matches!(mode, BrownoutMode::Enabled)
            && matches!(status, RegionHealthStatus::Healthy)
        {
            RoutingReasonCode::BrownoutHealthyPreference
        } else if matches!(mode, BrownoutMode::Enabled)
            && matches!(status, RegionHealthStatus::Degraded)
        {
            RoutingReasonCode::BrownoutDegradedFallback
        } else {
            RoutingReasonCode::WeightedPrimary
        };

        WeightedRoutingDecision {
            selected_region_id: Some(region_id),
            selected_tier: Some(tier),
            effective_weight: Some(weight),
            reason_code,
        }
    }

    fn effective_weight(
        &self,
        base_weight: u32,
        status: RegionHealthStatus,
        mode: BrownoutMode,
    ) -> u32 {
        if matches!(mode, BrownoutMode::Enabled) && matches!(status, RegionHealthStatus::Degraded) {
            return base_weight.saturating_mul(self.brownout.degraded_weight_percent as u32) / 100;
        }
        base_weight
    }
}

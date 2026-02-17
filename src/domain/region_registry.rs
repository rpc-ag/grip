use std::collections::{HashMap, VecDeque};
use std::time::{Duration, SystemTime};
use thiserror::Error;

pub const DEFAULT_HEALTH_PROPAGATION_P99_BUDGET: Duration = Duration::from_secs(5);
pub const DEFAULT_STALE_HEALTH_CUTOFF: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RegionId(String);

impl RegionId {
    pub fn new(value: impl AsRef<str>) -> Result<Self, RegionRegistryError> {
        let value = value.as_ref().trim();
        if value.is_empty() {
            return Err(RegionRegistryError::InvalidRegionId);
        }
        Ok(Self(value.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RoutingNodeId(String);

impl RoutingNodeId {
    pub fn new(value: impl AsRef<str>) -> Result<Self, RegionRegistryError> {
        let value = value.as_ref().trim();
        if value.is_empty() {
            return Err(RegionRegistryError::InvalidRoutingNodeId);
        }
        Ok(Self(value.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RegionHealthStatus {
    Healthy,
    Degraded,
    Unhealthy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegionRegistryThresholds {
    pub propagation_p99_budget: Duration,
    pub stale_health_cutoff: Duration,
}

impl RegionRegistryThresholds {
    pub fn new(
        propagation_p99_budget: Duration,
        stale_health_cutoff: Duration,
    ) -> Result<Self, RegionRegistryError> {
        if propagation_p99_budget.is_zero() {
            return Err(RegionRegistryError::InvalidPropagationBudget);
        }
        if stale_health_cutoff.is_zero() {
            return Err(RegionRegistryError::InvalidStaleHealthCutoff);
        }

        Ok(Self {
            propagation_p99_budget,
            stale_health_cutoff,
        })
    }
}

impl Default for RegionRegistryThresholds {
    fn default() -> Self {
        Self {
            propagation_p99_budget: DEFAULT_HEALTH_PROPAGATION_P99_BUDGET,
            stale_health_cutoff: DEFAULT_STALE_HEALTH_CUTOFF,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegionHealthUpdate {
    pub sequence: u64,
    pub region_id: RegionId,
    pub status: RegionHealthStatus,
    pub observed_at: SystemTime,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegionRoutingEntry {
    pub region_id: RegionId,
    pub status: RegionHealthStatus,
    pub observed_at: SystemTime,
    pub age: Duration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum RegionRegistryError {
    #[error("propagation p99 budget must be non-zero")]
    InvalidPropagationBudget,
    #[error("stale health cutoff must be non-zero")]
    InvalidStaleHealthCutoff,
    #[error("region id must be non-empty")]
    InvalidRegionId,
    #[error("routing node id must be non-empty")]
    InvalidRoutingNodeId,
    #[error("time moved backwards while evaluating health propagation")]
    TimeSkew,
    #[error("sequence counter overflowed")]
    SequenceOverflow,
}

#[derive(Debug, Clone)]
pub struct RegionRegistry {
    thresholds: RegionRegistryThresholds,
    next_sequence: u64,
    latest_updates: HashMap<RegionId, RegionHealthUpdate>,
    dissemination_queue: VecDeque<RegionHealthUpdate>,
    node_last_sequence: HashMap<RoutingNodeId, u64>,
    node_views: HashMap<RoutingNodeId, HashMap<RegionId, RegionHealthUpdate>>,
    propagation_samples: Vec<Duration>,
}

impl RegionRegistry {
    pub fn new(thresholds: RegionRegistryThresholds) -> Result<Self, RegionRegistryError> {
        let thresholds = RegionRegistryThresholds::new(
            thresholds.propagation_p99_budget,
            thresholds.stale_health_cutoff,
        )?;
        Ok(Self {
            thresholds,
            next_sequence: 1,
            latest_updates: HashMap::new(),
            dissemination_queue: VecDeque::new(),
            node_last_sequence: HashMap::new(),
            node_views: HashMap::new(),
            propagation_samples: Vec::new(),
        })
    }

    pub fn thresholds(&self) -> RegionRegistryThresholds {
        self.thresholds
    }

    pub fn record_region_health(
        &mut self,
        region_id: RegionId,
        status: RegionHealthStatus,
        observed_at: SystemTime,
    ) -> Result<RegionHealthUpdate, RegionRegistryError> {
        let sequence = self.next_sequence;
        self.next_sequence = self
            .next_sequence
            .checked_add(1)
            .ok_or(RegionRegistryError::SequenceOverflow)?;

        let update = RegionHealthUpdate {
            sequence,
            region_id: region_id.clone(),
            status,
            observed_at,
        };
        self.latest_updates.insert(region_id, update.clone());
        self.dissemination_queue.push_back(update.clone());
        Ok(update)
    }

    pub fn disseminate_to_node(
        &mut self,
        node_id: RoutingNodeId,
        delivered_at: SystemTime,
    ) -> Result<usize, RegionRegistryError> {
        let last_delivered_sequence = *self.node_last_sequence.get(&node_id).unwrap_or(&0);
        let mut delivered_count = 0_usize;
        let node_view = self.node_views.entry(node_id.clone()).or_default();
        let mut newest_sequence = last_delivered_sequence;

        for update in self
            .dissemination_queue
            .iter()
            .filter(|update| update.sequence > last_delivered_sequence)
        {
            let lag = delivered_at
                .duration_since(update.observed_at)
                .map_err(|_| RegionRegistryError::TimeSkew)?;
            self.propagation_samples.push(lag);
            node_view.insert(update.region_id.clone(), update.clone());
            newest_sequence = update.sequence;
            delivered_count += 1;
        }

        if delivered_count > 0 {
            self.node_last_sequence.insert(node_id, newest_sequence);
        }

        Ok(delivered_count)
    }

    pub fn routing_regions_for_node(
        &self,
        node_id: &RoutingNodeId,
        now: SystemTime,
    ) -> Result<Vec<RegionRoutingEntry>, RegionRegistryError> {
        let Some(node_view) = self.node_views.get(node_id) else {
            return Ok(Vec::new());
        };

        let mut routing_regions = Vec::new();
        for update in node_view.values() {
            let age = now
                .duration_since(update.observed_at)
                .map_err(|_| RegionRegistryError::TimeSkew)?;
            if age > self.thresholds.stale_health_cutoff {
                continue;
            }

            routing_regions.push(RegionRoutingEntry {
                region_id: update.region_id.clone(),
                status: update.status,
                observed_at: update.observed_at,
                age,
            });
        }

        routing_regions
            .sort_by(|left, right| left.region_id.as_str().cmp(right.region_id.as_str()));
        Ok(routing_regions)
    }

    pub fn propagation_p99(&self) -> Option<Duration> {
        if self.propagation_samples.is_empty() {
            return None;
        }

        let mut sorted = self.propagation_samples.clone();
        sorted.sort_unstable();

        let len = sorted.len();
        let rank = (len * 99).div_ceil(100);
        let index = rank.saturating_sub(1);
        sorted.get(index).copied()
    }

    pub fn is_propagation_within_budget(&self) -> bool {
        let Some(p99) = self.propagation_p99() else {
            return true;
        };
        p99 <= self.thresholds.propagation_p99_budget
    }
}

impl Default for RegionRegistry {
    fn default() -> Self {
        Self::new(RegionRegistryThresholds::default())
            .expect("default region registry thresholds must be valid")
    }
}

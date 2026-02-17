use std::collections::VecDeque;
use std::fmt;
use thiserror::Error;

pub const DEFAULT_INTERNAL_EVENT_RING_CAPACITY: usize = 256;
pub const DEFAULT_CHAOS_MAX_DELAY_MS: u64 = 250;
pub const DEFAULT_CHAOS_MAX_SLOW_STORAGE_MS: u64 = 500;
pub const DEFAULT_SELF_PROTECTION_QUEUE_SATURATION_PCT: u8 = 95;
pub const DEFAULT_SELF_PROTECTION_MEMORY_UTILIZATION_PCT: u8 = 85;
pub const DEFAULT_SELF_PROTECTION_FD_UTILIZATION_PCT: u8 = 90;
pub const DEFAULT_SELF_PROTECTION_SUSTAINED_SECS: u64 = 60;
pub const DEFAULT_SELF_PROTECTION_RECOVERY_CLEARANCE_PCT: u8 = 80;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RuntimeHealthState {
    Healthy,
    Degraded,
    Fatal,
}

impl RuntimeHealthState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Healthy => "healthy",
            Self::Degraded => "degraded",
            Self::Fatal => "fatal",
        }
    }
}

impl fmt::Display for RuntimeHealthState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InternalEventSeverity {
    Info,
    Warning,
    Error,
    Fatal,
}

impl InternalEventSeverity {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Warning => "warning",
            Self::Error => "error",
            Self::Fatal => "fatal",
        }
    }
}

impl fmt::Display for InternalEventSeverity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InternalEvent {
    pub unix_secs: u64,
    pub component: String,
    pub event_code: String,
    pub message: String,
    pub severity: InternalEventSeverity,
    pub state: RuntimeHealthState,
}

impl InternalEvent {
    pub fn new(
        unix_secs: u64,
        component: impl AsRef<str>,
        event_code: impl AsRef<str>,
        message: impl AsRef<str>,
        severity: InternalEventSeverity,
        state: RuntimeHealthState,
    ) -> Result<Self, IntrospectionResilienceError> {
        if unix_secs == 0 {
            return Err(IntrospectionResilienceError::InvalidEventTimestamp);
        }
        let component = component.as_ref().trim();
        if component.is_empty() {
            return Err(IntrospectionResilienceError::InvalidEventComponent);
        }
        let event_code = event_code.as_ref().trim();
        if event_code.is_empty() {
            return Err(IntrospectionResilienceError::InvalidEventCode);
        }
        let message = message.as_ref().trim();
        if message.is_empty() {
            return Err(IntrospectionResilienceError::InvalidEventMessage);
        }

        Ok(Self {
            unix_secs,
            component: component.to_string(),
            event_code: event_code.to_string(),
            message: message.to_string(),
            severity,
            state,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InternalEventExport {
    pub trigger_state: RuntimeHealthState,
    pub dropped_events: u64,
    pub events: Vec<InternalEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InternalEventRingBuffer {
    capacity: usize,
    dropped_events: u64,
    events: VecDeque<InternalEvent>,
}

impl InternalEventRingBuffer {
    pub fn new(capacity: usize) -> Result<Self, IntrospectionResilienceError> {
        if capacity == 0 {
            return Err(IntrospectionResilienceError::InvalidRingCapacity);
        }
        Ok(Self {
            capacity,
            dropped_events: 0,
            events: VecDeque::with_capacity(capacity),
        })
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn len(&self) -> usize {
        self.events.len()
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    pub fn dropped_events(&self) -> u64 {
        self.dropped_events
    }

    pub fn push(&mut self, event: InternalEvent) {
        if self.events.len() >= self.capacity {
            self.events.pop_front();
            self.dropped_events = self.dropped_events.saturating_add(1);
        }
        self.events.push_back(event);
    }

    pub fn events(&self) -> impl Iterator<Item = &InternalEvent> {
        self.events.iter()
    }

    pub fn export_on_transition(
        &self,
        next_state: RuntimeHealthState,
    ) -> Option<InternalEventExport> {
        if next_state == RuntimeHealthState::Healthy {
            return None;
        }
        Some(InternalEventExport {
            trigger_state: next_state,
            dropped_events: self.dropped_events,
            events: self.events.iter().cloned().collect::<Vec<_>>(),
        })
    }
}

impl Default for InternalEventRingBuffer {
    fn default() -> Self {
        Self::new(DEFAULT_INTERNAL_EVENT_RING_CAPACITY)
            .expect("default internal event ring capacity must be valid")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeterministicChaosConfig {
    pub seed: u64,
    pub delay_probability_pct: u8,
    pub drop_probability_pct: u8,
    pub reset_probability_pct: u8,
    pub slow_storage_probability_pct: u8,
    pub max_delay_ms: u64,
    pub max_slow_storage_ms: u64,
}

impl DeterministicChaosConfig {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        seed: u64,
        delay_probability_pct: u8,
        drop_probability_pct: u8,
        reset_probability_pct: u8,
        slow_storage_probability_pct: u8,
        max_delay_ms: u64,
        max_slow_storage_ms: u64,
    ) -> Result<Self, IntrospectionResilienceError> {
        validate_probability("delay_probability_pct", delay_probability_pct)?;
        validate_probability("drop_probability_pct", drop_probability_pct)?;
        validate_probability("reset_probability_pct", reset_probability_pct)?;
        validate_probability("slow_storage_probability_pct", slow_storage_probability_pct)?;

        let total = u16::from(delay_probability_pct)
            + u16::from(drop_probability_pct)
            + u16::from(reset_probability_pct)
            + u16::from(slow_storage_probability_pct);
        if total > 100 {
            return Err(
                IntrospectionResilienceError::ChaosProbabilityBudgetExceeded {
                    observed_total: total,
                },
            );
        }
        if max_delay_ms == 0 {
            return Err(IntrospectionResilienceError::InvalidChaosDelayBudget);
        }
        if max_slow_storage_ms == 0 {
            return Err(IntrospectionResilienceError::InvalidChaosSlowStorageBudget);
        }

        Ok(Self {
            seed,
            delay_probability_pct,
            drop_probability_pct,
            reset_probability_pct,
            slow_storage_probability_pct,
            max_delay_ms,
            max_slow_storage_ms,
        })
    }
}

impl Default for DeterministicChaosConfig {
    fn default() -> Self {
        Self {
            seed: 20260216,
            delay_probability_pct: 15,
            drop_probability_pct: 5,
            reset_probability_pct: 3,
            slow_storage_probability_pct: 7,
            max_delay_ms: DEFAULT_CHAOS_MAX_DELAY_MS,
            max_slow_storage_ms: DEFAULT_CHAOS_MAX_SLOW_STORAGE_MS,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChaosInjectionDecision {
    None,
    Delay { millis: u64 },
    Drop,
    ResetConnection,
    SlowStorage { millis: u64 },
}

impl ChaosInjectionDecision {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Delay { .. } => "delay",
            Self::Drop => "drop",
            Self::ResetConnection => "reset_connection",
            Self::SlowStorage { .. } => "slow_storage",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChaosTimelineEvent {
    pub step: u64,
    pub decision: ChaosInjectionDecision,
}

pub fn generate_deterministic_chaos_timeline(
    config: DeterministicChaosConfig,
    steps: usize,
) -> Result<Vec<ChaosTimelineEvent>, IntrospectionResilienceError> {
    DeterministicChaosConfig::new(
        config.seed,
        config.delay_probability_pct,
        config.drop_probability_pct,
        config.reset_probability_pct,
        config.slow_storage_probability_pct,
        config.max_delay_ms,
        config.max_slow_storage_ms,
    )?;
    if steps == 0 {
        return Err(IntrospectionResilienceError::InvalidChaosStepCount);
    }

    Ok((0..steps)
        .map(|step| {
            let step = u64::try_from(step).unwrap_or(u64::MAX);
            ChaosTimelineEvent {
                step,
                decision: deterministic_chaos_decision(config, step),
            }
        })
        .collect::<Vec<_>>())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimeSelfProtectionThresholds {
    pub queue_saturation_pct: u8,
    pub queue_sustain_secs: u64,
    pub memory_utilization_pct: u8,
    pub memory_sustain_secs: u64,
    pub fd_utilization_pct: u8,
    pub fd_sustain_secs: u64,
    pub recovery_clearance_pct: u8,
}

impl RuntimeSelfProtectionThresholds {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        queue_saturation_pct: u8,
        queue_sustain_secs: u64,
        memory_utilization_pct: u8,
        memory_sustain_secs: u64,
        fd_utilization_pct: u8,
        fd_sustain_secs: u64,
        recovery_clearance_pct: u8,
    ) -> Result<Self, IntrospectionResilienceError> {
        validate_threshold_percentage("queue_saturation_pct", queue_saturation_pct)?;
        validate_threshold_percentage("memory_utilization_pct", memory_utilization_pct)?;
        validate_threshold_percentage("fd_utilization_pct", fd_utilization_pct)?;
        validate_threshold_duration("queue_sustain_secs", queue_sustain_secs)?;
        validate_threshold_duration("memory_sustain_secs", memory_sustain_secs)?;
        validate_threshold_duration("fd_sustain_secs", fd_sustain_secs)?;
        validate_threshold_percentage("recovery_clearance_pct", recovery_clearance_pct)?;

        let min_degrade_threshold = queue_saturation_pct
            .min(memory_utilization_pct)
            .min(fd_utilization_pct);
        if recovery_clearance_pct >= min_degrade_threshold {
            return Err(
                IntrospectionResilienceError::InvalidRecoveryClearancePercentage {
                    observed: recovery_clearance_pct,
                    min_required_below: min_degrade_threshold,
                },
            );
        }

        Ok(Self {
            queue_saturation_pct,
            queue_sustain_secs,
            memory_utilization_pct,
            memory_sustain_secs,
            fd_utilization_pct,
            fd_sustain_secs,
            recovery_clearance_pct,
        })
    }
}

impl Default for RuntimeSelfProtectionThresholds {
    fn default() -> Self {
        Self {
            queue_saturation_pct: DEFAULT_SELF_PROTECTION_QUEUE_SATURATION_PCT,
            queue_sustain_secs: DEFAULT_SELF_PROTECTION_SUSTAINED_SECS,
            memory_utilization_pct: DEFAULT_SELF_PROTECTION_MEMORY_UTILIZATION_PCT,
            memory_sustain_secs: DEFAULT_SELF_PROTECTION_SUSTAINED_SECS,
            fd_utilization_pct: DEFAULT_SELF_PROTECTION_FD_UTILIZATION_PCT,
            fd_sustain_secs: DEFAULT_SELF_PROTECTION_SUSTAINED_SECS,
            recovery_clearance_pct: DEFAULT_SELF_PROTECTION_RECOVERY_CLEARANCE_PCT,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimePressureSample {
    pub unix_secs: u64,
    pub queue_saturation_pct: u8,
    pub queue_sustain_secs: u64,
    pub memory_utilization_pct: u8,
    pub memory_sustain_secs: u64,
    pub fd_utilization_pct: u8,
    pub fd_sustain_secs: u64,
    pub process_safety_failure: bool,
}

impl RuntimePressureSample {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        unix_secs: u64,
        queue_saturation_pct: u8,
        queue_sustain_secs: u64,
        memory_utilization_pct: u8,
        memory_sustain_secs: u64,
        fd_utilization_pct: u8,
        fd_sustain_secs: u64,
        process_safety_failure: bool,
    ) -> Result<Self, IntrospectionResilienceError> {
        if unix_secs == 0 {
            return Err(IntrospectionResilienceError::InvalidSampleTimestamp);
        }
        validate_observed_percentage("queue_saturation_pct", queue_saturation_pct)?;
        validate_observed_percentage("memory_utilization_pct", memory_utilization_pct)?;
        validate_observed_percentage("fd_utilization_pct", fd_utilization_pct)?;

        Ok(Self {
            unix_secs,
            queue_saturation_pct,
            queue_sustain_secs,
            memory_utilization_pct,
            memory_sustain_secs,
            fd_utilization_pct,
            fd_sustain_secs,
            process_safety_failure,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeSelfProtectionAction {
    StayHealthy,
    EnterDegraded,
    RemainDegraded,
    RecoverToHealthy,
    EscalateFatal,
    RemainFatal,
}

impl RuntimeSelfProtectionAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::StayHealthy => "stay_healthy",
            Self::EnterDegraded => "enter_degraded",
            Self::RemainDegraded => "remain_degraded",
            Self::RecoverToHealthy => "recover_to_healthy",
            Self::EscalateFatal => "escalate_fatal",
            Self::RemainFatal => "remain_fatal",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeSelfProtectionEvaluation {
    pub previous_state: RuntimeHealthState,
    pub next_state: RuntimeHealthState,
    pub action: RuntimeSelfProtectionAction,
    pub reasons: Vec<String>,
    pub event_export: Option<InternalEventExport>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeSelfProtectionController {
    thresholds: RuntimeSelfProtectionThresholds,
    state: RuntimeHealthState,
}

impl RuntimeSelfProtectionController {
    pub fn new(
        thresholds: RuntimeSelfProtectionThresholds,
    ) -> Result<Self, IntrospectionResilienceError> {
        let thresholds = RuntimeSelfProtectionThresholds::new(
            thresholds.queue_saturation_pct,
            thresholds.queue_sustain_secs,
            thresholds.memory_utilization_pct,
            thresholds.memory_sustain_secs,
            thresholds.fd_utilization_pct,
            thresholds.fd_sustain_secs,
            thresholds.recovery_clearance_pct,
        )?;
        Ok(Self {
            thresholds,
            state: RuntimeHealthState::Healthy,
        })
    }

    pub fn thresholds(&self) -> RuntimeSelfProtectionThresholds {
        self.thresholds
    }

    pub fn state(&self) -> RuntimeHealthState {
        self.state
    }

    pub fn evaluate(
        &mut self,
        sample: RuntimePressureSample,
        event_ring: &mut InternalEventRingBuffer,
    ) -> Result<RuntimeSelfProtectionEvaluation, IntrospectionResilienceError> {
        RuntimePressureSample::new(
            sample.unix_secs,
            sample.queue_saturation_pct,
            sample.queue_sustain_secs,
            sample.memory_utilization_pct,
            sample.memory_sustain_secs,
            sample.fd_utilization_pct,
            sample.fd_sustain_secs,
            sample.process_safety_failure,
        )?;

        let previous_state = self.state;
        let mut reasons = Vec::new();

        let queue_breach = sample.queue_saturation_pct >= self.thresholds.queue_saturation_pct
            && sample.queue_sustain_secs >= self.thresholds.queue_sustain_secs;
        if queue_breach {
            reasons.push(format!(
                "queue saturation {}% sustained {}s exceeds threshold {}% for {}s",
                sample.queue_saturation_pct,
                sample.queue_sustain_secs,
                self.thresholds.queue_saturation_pct,
                self.thresholds.queue_sustain_secs
            ));
        }

        let memory_breach = sample.memory_utilization_pct >= self.thresholds.memory_utilization_pct
            && sample.memory_sustain_secs >= self.thresholds.memory_sustain_secs;
        if memory_breach {
            reasons.push(format!(
                "memory utilization {}% sustained {}s exceeds threshold {}% for {}s",
                sample.memory_utilization_pct,
                sample.memory_sustain_secs,
                self.thresholds.memory_utilization_pct,
                self.thresholds.memory_sustain_secs
            ));
        }

        let fd_breach = sample.fd_utilization_pct >= self.thresholds.fd_utilization_pct
            && sample.fd_sustain_secs >= self.thresholds.fd_sustain_secs;
        if fd_breach {
            reasons.push(format!(
                "fd utilization {}% sustained {}s exceeds threshold {}% for {}s",
                sample.fd_utilization_pct,
                sample.fd_sustain_secs,
                self.thresholds.fd_utilization_pct,
                self.thresholds.fd_sustain_secs
            ));
        }

        let process_safety_failure = sample.process_safety_failure;
        if process_safety_failure {
            reasons.push("process safety failure detected (panic/abort/oom signal)".to_string());
        }

        let sustained_pressure = queue_breach || memory_breach || fd_breach;
        let cleared_for_recovery = sample.queue_saturation_pct
            <= self.thresholds.recovery_clearance_pct
            && sample.memory_utilization_pct <= self.thresholds.recovery_clearance_pct
            && sample.fd_utilization_pct <= self.thresholds.recovery_clearance_pct
            && !sustained_pressure;

        let (next_state, action) = if process_safety_failure {
            (
                RuntimeHealthState::Fatal,
                if previous_state == RuntimeHealthState::Fatal {
                    RuntimeSelfProtectionAction::RemainFatal
                } else {
                    RuntimeSelfProtectionAction::EscalateFatal
                },
            )
        } else {
            match previous_state {
                RuntimeHealthState::Healthy => {
                    if sustained_pressure {
                        (
                            RuntimeHealthState::Degraded,
                            RuntimeSelfProtectionAction::EnterDegraded,
                        )
                    } else {
                        (
                            RuntimeHealthState::Healthy,
                            RuntimeSelfProtectionAction::StayHealthy,
                        )
                    }
                }
                RuntimeHealthState::Degraded => {
                    if sustained_pressure || !cleared_for_recovery {
                        (
                            RuntimeHealthState::Degraded,
                            RuntimeSelfProtectionAction::RemainDegraded,
                        )
                    } else {
                        (
                            RuntimeHealthState::Healthy,
                            RuntimeSelfProtectionAction::RecoverToHealthy,
                        )
                    }
                }
                RuntimeHealthState::Fatal => (
                    RuntimeHealthState::Fatal,
                    RuntimeSelfProtectionAction::RemainFatal,
                ),
            }
        };

        self.state = next_state;
        let severity = match next_state {
            RuntimeHealthState::Healthy => InternalEventSeverity::Info,
            RuntimeHealthState::Degraded => InternalEventSeverity::Warning,
            RuntimeHealthState::Fatal => InternalEventSeverity::Fatal,
        };
        let message = if reasons.is_empty() {
            format!("self-protection action `{}`", action.as_str())
        } else {
            format!(
                "self-protection action `{}`: {}",
                action.as_str(),
                reasons.join("; ")
            )
        };
        let event = InternalEvent::new(
            sample.unix_secs,
            "runtime.self_protection",
            action.as_str(),
            message,
            severity,
            next_state,
        )?;
        event_ring.push(event);

        let event_export = if previous_state != next_state {
            event_ring.export_on_transition(next_state)
        } else {
            None
        };

        Ok(RuntimeSelfProtectionEvaluation {
            previous_state,
            next_state,
            action,
            reasons,
            event_export,
        })
    }
}

pub fn render_internal_event_export_markdown(export: &InternalEventExport) -> String {
    let mut markdown = String::new();
    markdown.push_str("# Phase 03 Internal Event Ring Buffer Export\n\n");
    markdown.push_str(&format!(
        "- trigger state: `{}`\n- dropped events: `{}`\n- exported events: `{}`\n\n",
        export.trigger_state,
        export.dropped_events,
        export.events.len()
    ));
    markdown.push_str("| unix_secs | component | event_code | severity | state | message |\n");
    markdown.push_str("| ---: | --- | --- | --- | --- | --- |\n");
    for event in &export.events {
        markdown.push_str(&format!(
            "| {} | `{}` | `{}` | `{}` | `{}` | {} |\n",
            event.unix_secs,
            event.component,
            event.event_code,
            event.severity,
            event.state,
            event.message
        ));
    }
    markdown
}

pub fn render_deterministic_chaos_timeline_markdown(
    config: DeterministicChaosConfig,
    timeline: &[ChaosTimelineEvent],
) -> String {
    let mut markdown = String::new();
    markdown.push_str("# Phase 03 Deterministic Chaos Timeline\n\n");
    markdown.push_str(&format!(
        "- seed: `{}`\n- probabilities: delay=`{}%`, drop=`{}%`, reset=`{}%`, slow_storage=`{}%`\n- max delay: `{}ms`\n- max slow-storage delay: `{}ms`\n\n",
        config.seed,
        config.delay_probability_pct,
        config.drop_probability_pct,
        config.reset_probability_pct,
        config.slow_storage_probability_pct,
        config.max_delay_ms,
        config.max_slow_storage_ms
    ));
    markdown.push_str("| step | decision |\n");
    markdown.push_str("| ---: | --- |\n");
    for event in timeline {
        let detail = match event.decision {
            ChaosInjectionDecision::None => "none".to_string(),
            ChaosInjectionDecision::Delay { millis } => format!("delay({millis}ms)"),
            ChaosInjectionDecision::Drop => "drop".to_string(),
            ChaosInjectionDecision::ResetConnection => "reset_connection".to_string(),
            ChaosInjectionDecision::SlowStorage { millis } => {
                format!("slow_storage({millis}ms)")
            }
        };
        markdown.push_str(&format!("| {} | `{}` |\n", event.step, detail));
    }
    markdown
}

pub fn render_runtime_self_protection_evaluation_markdown(
    evaluation: &RuntimeSelfProtectionEvaluation,
) -> String {
    let mut markdown = String::new();
    markdown.push_str("# Phase 03 Runtime Self-Protection Evaluation\n\n");
    markdown.push_str(&format!(
        "- previous state: `{}`\n- next state: `{}`\n- action: `{}`\n",
        evaluation.previous_state,
        evaluation.next_state,
        evaluation.action.as_str()
    ));
    if evaluation.reasons.is_empty() {
        markdown.push_str("- reasons: none\n");
    } else {
        markdown.push_str("- reasons:\n");
        for reason in &evaluation.reasons {
            markdown.push_str(&format!("  - {}\n", reason));
        }
    }
    markdown
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum IntrospectionResilienceError {
    #[error("internal event ring capacity must be >= 1")]
    InvalidRingCapacity,
    #[error("internal event timestamp must be > 0")]
    InvalidEventTimestamp,
    #[error("internal event component must be non-empty")]
    InvalidEventComponent,
    #[error("internal event code must be non-empty")]
    InvalidEventCode,
    #[error("internal event message must be non-empty")]
    InvalidEventMessage,
    #[error("chaos probability `{field}` must be in range 0..=100 (observed {observed})")]
    InvalidChaosProbability { field: &'static str, observed: u8 },
    #[error("chaos probability total must be <= 100 (observed {observed_total})")]
    ChaosProbabilityBudgetExceeded { observed_total: u16 },
    #[error("chaos max delay budget must be > 0ms")]
    InvalidChaosDelayBudget,
    #[error("chaos max slow-storage budget must be > 0ms")]
    InvalidChaosSlowStorageBudget,
    #[error("chaos timeline step count must be >= 1")]
    InvalidChaosStepCount,
    #[error("threshold percentage `{field}` must be in range 1..=100 (observed {observed})")]
    InvalidThresholdPercentage { field: &'static str, observed: u8 },
    #[error("threshold duration `{field}` must be > 0s (observed {observed_secs})")]
    InvalidThresholdDuration {
        field: &'static str,
        observed_secs: u64,
    },
    #[error(
        "recovery clearance percentage must be below degrade threshold {min_required_below}% (observed {observed}%)"
    )]
    InvalidRecoveryClearancePercentage {
        observed: u8,
        min_required_below: u8,
    },
    #[error("runtime pressure sample timestamp must be > 0")]
    InvalidSampleTimestamp,
    #[error("observed percentage `{field}` must be in range 0..=100 (observed {observed})")]
    InvalidObservedPercentage { field: &'static str, observed: u8 },
}

fn validate_probability(
    field: &'static str,
    observed: u8,
) -> Result<(), IntrospectionResilienceError> {
    if observed > 100 {
        return Err(IntrospectionResilienceError::InvalidChaosProbability { field, observed });
    }
    Ok(())
}

fn validate_threshold_percentage(
    field: &'static str,
    observed: u8,
) -> Result<(), IntrospectionResilienceError> {
    if !(1..=100).contains(&observed) {
        return Err(IntrospectionResilienceError::InvalidThresholdPercentage { field, observed });
    }
    Ok(())
}

fn validate_threshold_duration(
    field: &'static str,
    observed_secs: u64,
) -> Result<(), IntrospectionResilienceError> {
    if observed_secs == 0 {
        return Err(IntrospectionResilienceError::InvalidThresholdDuration {
            field,
            observed_secs,
        });
    }
    Ok(())
}

fn validate_observed_percentage(
    field: &'static str,
    observed: u8,
) -> Result<(), IntrospectionResilienceError> {
    if observed > 100 {
        return Err(IntrospectionResilienceError::InvalidObservedPercentage { field, observed });
    }
    Ok(())
}

fn deterministic_chaos_decision(
    config: DeterministicChaosConfig,
    step: u64,
) -> ChaosInjectionDecision {
    let bucket = splitmix64(config.seed ^ step) % 100;
    let delay_boundary = u64::from(config.delay_probability_pct);
    let drop_boundary = delay_boundary + u64::from(config.drop_probability_pct);
    let reset_boundary = drop_boundary + u64::from(config.reset_probability_pct);
    let slow_storage_boundary = reset_boundary + u64::from(config.slow_storage_probability_pct);

    if bucket < delay_boundary {
        let millis = 1 + (splitmix64(config.seed ^ step ^ 0xD1A1) % config.max_delay_ms);
        return ChaosInjectionDecision::Delay { millis };
    }
    if bucket < drop_boundary {
        return ChaosInjectionDecision::Drop;
    }
    if bucket < reset_boundary {
        return ChaosInjectionDecision::ResetConnection;
    }
    if bucket < slow_storage_boundary {
        let millis =
            1 + (splitmix64(config.seed ^ step ^ 0x5100_5700) % config.max_slow_storage_ms);
        return ChaosInjectionDecision::SlowStorage { millis };
    }

    ChaosInjectionDecision::None
}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[cfg(test)]
mod tests {
    use super::{
        generate_deterministic_chaos_timeline, DeterministicChaosConfig, InternalEvent,
        InternalEventRingBuffer, InternalEventSeverity, IntrospectionResilienceError,
        RuntimeHealthState, RuntimePressureSample, RuntimeSelfProtectionAction,
        RuntimeSelfProtectionController, RuntimeSelfProtectionThresholds,
    };

    #[test]
    fn ring_buffer_eviction_preserves_recent_order() {
        let mut ring = InternalEventRingBuffer::new(2).expect("ring");
        ring.push(
            InternalEvent::new(
                1,
                "introspection.worker",
                "a",
                "first",
                InternalEventSeverity::Info,
                RuntimeHealthState::Healthy,
            )
            .expect("event"),
        );
        ring.push(
            InternalEvent::new(
                2,
                "introspection.worker",
                "b",
                "second",
                InternalEventSeverity::Info,
                RuntimeHealthState::Healthy,
            )
            .expect("event"),
        );
        ring.push(
            InternalEvent::new(
                3,
                "introspection.worker",
                "c",
                "third",
                InternalEventSeverity::Warning,
                RuntimeHealthState::Degraded,
            )
            .expect("event"),
        );
        let export = ring
            .export_on_transition(RuntimeHealthState::Degraded)
            .expect("export");
        assert_eq!(export.events.len(), 2);
        assert_eq!(export.events[0].event_code, "b");
        assert_eq!(export.events[1].event_code, "c");
        assert_eq!(export.dropped_events, 1);
    }

    #[test]
    fn chaos_timeline_is_reproducible_for_same_seed() {
        let config = DeterministicChaosConfig::new(7, 20, 20, 20, 20, 200, 400).expect("config");
        let a = generate_deterministic_chaos_timeline(config, 32).expect("timeline");
        let b = generate_deterministic_chaos_timeline(config, 32).expect("timeline");
        assert_eq!(a, b);
    }

    #[test]
    fn self_protection_transitions_to_degraded_on_sustained_pressure() {
        let thresholds = RuntimeSelfProtectionThresholds::default();
        let mut controller = RuntimeSelfProtectionController::new(thresholds).expect("controller");
        let mut ring = InternalEventRingBuffer::default();
        let sample = RuntimePressureSample::new(10, 96, 70, 70, 10, 30, 10, false).expect("sample");

        let evaluation = controller.evaluate(sample, &mut ring).expect("evaluation");
        assert_eq!(evaluation.next_state, RuntimeHealthState::Degraded);
        assert_eq!(
            evaluation.action,
            RuntimeSelfProtectionAction::EnterDegraded
        );
        assert!(evaluation
            .reasons
            .iter()
            .any(|reason| reason.contains("queue saturation")));
        assert!(evaluation.event_export.is_some());
    }

    #[test]
    fn invalid_chaos_probability_budget_is_rejected() {
        let err = DeterministicChaosConfig::new(11, 50, 40, 20, 0, 100, 100).expect_err("error");
        assert!(matches!(
            err,
            IntrospectionResilienceError::ChaosProbabilityBudgetExceeded {
                observed_total: 110
            }
        ));
    }
}

use thiserror::Error;

pub const MAX_ALLOWLISTED_LABELS_PER_METRIC: usize = 8;
pub const ALLOWLISTED_LABEL_KEY_NAMES: &str =
    "transport_kind, decode_error_class, component, state, latency_stage";
pub const FORBIDDEN_DYNAMIC_LABEL_KEYS: [&str; 12] = [
    "session_id",
    "stream_id",
    "peer",
    "request_id",
    "endpoint",
    "domain",
    "token",
    "user_id",
    "trace_id",
    "span_id",
    "correlation_id",
    "workspace_id",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum MetricLabelKey {
    TransportKind,
    DecodeErrorClass,
    Component,
    State,
    LatencyStage,
}

impl MetricLabelKey {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::TransportKind => "transport_kind",
            Self::DecodeErrorClass => "decode_error_class",
            Self::Component => "component",
            Self::State => "state",
            Self::LatencyStage => "latency_stage",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransportKindLabel {
    Quic,
    Ws,
}

impl TransportKindLabel {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Quic => "quic",
            Self::Ws => "ws",
        }
    }

    fn parse(raw: &str) -> Result<Self, MetricLabelPolicyError> {
        match canonicalize_token(raw).as_str() {
            "quic" => Ok(Self::Quic),
            "ws" => Ok(Self::Ws),
            _ => Err(MetricLabelPolicyError::InvalidLabelValue {
                key: MetricLabelKey::TransportKind.as_str(),
                value: raw.trim().to_string(),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DecodeErrorClassLabel {
    Malformed,
    UnsupportedVersion,
    LimitExceeded,
    Internal,
}

impl DecodeErrorClassLabel {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Malformed => "malformed",
            Self::UnsupportedVersion => "unsupported_version",
            Self::LimitExceeded => "limit_exceeded",
            Self::Internal => "internal",
        }
    }

    fn parse(raw: &str) -> Result<Self, MetricLabelPolicyError> {
        match canonicalize_token(raw).as_str() {
            "malformed" => Ok(Self::Malformed),
            "unsupported_version" => Ok(Self::UnsupportedVersion),
            "limit_exceeded" => Ok(Self::LimitExceeded),
            "internal" => Ok(Self::Internal),
            _ => Err(MetricLabelPolicyError::InvalidLabelValue {
                key: MetricLabelKey::DecodeErrorClass.as_str(),
                value: raw.trim().to_string(),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ComponentLabel {
    Transport,
    Decode,
    Persistence,
    Replay,
    Introspection,
    Runtime,
}

impl ComponentLabel {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Transport => "transport",
            Self::Decode => "decode",
            Self::Persistence => "persistence",
            Self::Replay => "replay",
            Self::Introspection => "introspection",
            Self::Runtime => "runtime",
        }
    }

    fn parse(raw: &str) -> Result<Self, MetricLabelPolicyError> {
        match canonicalize_token(raw).as_str() {
            "transport" => Ok(Self::Transport),
            "decode" => Ok(Self::Decode),
            "persistence" => Ok(Self::Persistence),
            "replay" => Ok(Self::Replay),
            "introspection" => Ok(Self::Introspection),
            "runtime" => Ok(Self::Runtime),
            _ => Err(MetricLabelPolicyError::InvalidLabelValue {
                key: MetricLabelKey::Component.as_str(),
                value: raw.trim().to_string(),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RuntimeStateLabel {
    Healthy,
    Degraded,
    Fatal,
}

impl RuntimeStateLabel {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Healthy => "healthy",
            Self::Degraded => "degraded",
            Self::Fatal => "fatal",
        }
    }

    fn parse(raw: &str) -> Result<Self, MetricLabelPolicyError> {
        match canonicalize_token(raw).as_str() {
            "healthy" => Ok(Self::Healthy),
            "degraded" => Ok(Self::Degraded),
            "fatal" => Ok(Self::Fatal),
            _ => Err(MetricLabelPolicyError::InvalidLabelValue {
                key: MetricLabelKey::State.as_str(),
                value: raw.trim().to_string(),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LatencyStageLabel {
    Queue,
    Process,
    Io,
    Persistence,
    Backoff,
    Total,
}

impl LatencyStageLabel {
    pub const ALL: [Self; 6] = [
        Self::Queue,
        Self::Process,
        Self::Io,
        Self::Persistence,
        Self::Backoff,
        Self::Total,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Queue => "queue",
            Self::Process => "process",
            Self::Io => "io",
            Self::Persistence => "persistence",
            Self::Backoff => "backoff",
            Self::Total => "total",
        }
    }

    fn parse(raw: &str) -> Result<Self, MetricLabelPolicyError> {
        match canonicalize_token(raw).as_str() {
            "queue" => Ok(Self::Queue),
            "process" => Ok(Self::Process),
            "io" => Ok(Self::Io),
            "persistence" => Ok(Self::Persistence),
            "backoff" => Ok(Self::Backoff),
            "total" => Ok(Self::Total),
            _ => Err(MetricLabelPolicyError::InvalidLabelValue {
                key: MetricLabelKey::LatencyStage.as_str(),
                value: raw.trim().to_string(),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MetricLabelValue {
    TransportKind(TransportKindLabel),
    DecodeErrorClass(DecodeErrorClassLabel),
    Component(ComponentLabel),
    State(RuntimeStateLabel),
    LatencyStage(LatencyStageLabel),
}

impl MetricLabelValue {
    pub const fn key(self) -> MetricLabelKey {
        match self {
            Self::TransportKind(_) => MetricLabelKey::TransportKind,
            Self::DecodeErrorClass(_) => MetricLabelKey::DecodeErrorClass,
            Self::Component(_) => MetricLabelKey::Component,
            Self::State(_) => MetricLabelKey::State,
            Self::LatencyStage(_) => MetricLabelKey::LatencyStage,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::TransportKind(value) => value.as_str(),
            Self::DecodeErrorClass(value) => value.as_str(),
            Self::Component(value) => value.as_str(),
            Self::State(value) => value.as_str(),
            Self::LatencyStage(value) => value.as_str(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MetricLabel {
    key: MetricLabelKey,
    value: MetricLabelValue,
}

impl MetricLabel {
    pub const fn new(value: MetricLabelValue) -> Self {
        Self {
            key: value.key(),
            value,
        }
    }

    pub const fn key(self) -> MetricLabelKey {
        self.key
    }

    pub const fn value(self) -> MetricLabelValue {
        self.value
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetricLabelSet {
    labels: Vec<MetricLabel>,
}

impl MetricLabelSet {
    pub fn new() -> Self {
        Self {
            labels: Vec::with_capacity(MAX_ALLOWLISTED_LABELS_PER_METRIC),
        }
    }

    pub fn len(&self) -> usize {
        self.labels.len()
    }

    pub fn is_empty(&self) -> bool {
        self.labels.is_empty()
    }

    pub fn insert(&mut self, label: MetricLabel) -> Result<(), MetricLabelPolicyError> {
        if self.labels.iter().any(|existing| existing.key == label.key) {
            return Err(MetricLabelPolicyError::DuplicateLabelKey {
                key: label.key.as_str(),
            });
        }
        if self.labels.len() >= MAX_ALLOWLISTED_LABELS_PER_METRIC {
            return Err(MetricLabelPolicyError::TooManyLabels {
                observed: self.labels.len() + 1,
                max: MAX_ALLOWLISTED_LABELS_PER_METRIC,
            });
        }

        self.labels.push(label);
        self.labels.sort_unstable_by_key(|item| item.key);
        Ok(())
    }

    pub fn try_insert_external(
        &mut self,
        key: &str,
        value: &str,
    ) -> Result<(), MetricLabelPolicyError> {
        self.insert(parse_external_label(key, value)?)
    }

    pub fn iter(&self) -> impl Iterator<Item = MetricLabel> + '_ {
        self.labels.iter().copied()
    }

    pub fn render_prometheus_fragment(&self) -> String {
        if self.labels.is_empty() {
            return String::new();
        }

        let mut rendered = String::with_capacity(96);
        rendered.push('{');
        for (index, label) in self.labels.iter().enumerate() {
            if index > 0 {
                rendered.push(',');
            }
            rendered.push_str(label.key.as_str());
            rendered.push_str("=\"");
            rendered.push_str(label.value.as_str());
            rendered.push('"');
        }
        rendered.push('}');
        rendered
    }
}

impl Default for MetricLabelSet {
    fn default() -> Self {
        Self::new()
    }
}

pub fn parse_external_label(key: &str, value: &str) -> Result<MetricLabel, MetricLabelPolicyError> {
    let parsed_key = parse_allowlisted_label_key(key)?;
    let parsed_value = match parsed_key {
        MetricLabelKey::TransportKind => {
            MetricLabelValue::TransportKind(TransportKindLabel::parse(value)?)
        }
        MetricLabelKey::DecodeErrorClass => {
            MetricLabelValue::DecodeErrorClass(DecodeErrorClassLabel::parse(value)?)
        }
        MetricLabelKey::Component => MetricLabelValue::Component(ComponentLabel::parse(value)?),
        MetricLabelKey::State => MetricLabelValue::State(RuntimeStateLabel::parse(value)?),
        MetricLabelKey::LatencyStage => {
            MetricLabelValue::LatencyStage(LatencyStageLabel::parse(value)?)
        }
    };
    Ok(MetricLabel::new(parsed_value))
}

pub fn is_forbidden_dynamic_label_key(key: &str) -> bool {
    let normalized = canonicalize_token(key);
    FORBIDDEN_DYNAMIC_LABEL_KEYS
        .iter()
        .any(|forbidden| *forbidden == normalized)
}

fn parse_allowlisted_label_key(key: &str) -> Result<MetricLabelKey, MetricLabelPolicyError> {
    let normalized = canonicalize_token(key);
    if FORBIDDEN_DYNAMIC_LABEL_KEYS.contains(&normalized.as_str()) {
        return Err(MetricLabelPolicyError::ForbiddenDynamicLabelKey {
            key: key.trim().to_string(),
        });
    }

    match normalized.as_str() {
        "transport_kind" => Ok(MetricLabelKey::TransportKind),
        "decode_error_class" => Ok(MetricLabelKey::DecodeErrorClass),
        "component" => Ok(MetricLabelKey::Component),
        "state" => Ok(MetricLabelKey::State),
        "latency_stage" => Ok(MetricLabelKey::LatencyStage),
        _ => Err(MetricLabelPolicyError::UnknownLabelKey {
            key: key.trim().to_string(),
            allowlisted: ALLOWLISTED_LABEL_KEY_NAMES,
        }),
    }
}

fn canonicalize_token(value: &str) -> String {
    value.trim().to_ascii_lowercase()
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum MetricLabelPolicyError {
    #[error("forbidden dynamic label key `{key}`")]
    ForbiddenDynamicLabelKey { key: String },
    #[error("unknown metric label key `{key}`; allowlisted keys: {allowlisted}")]
    UnknownLabelKey {
        key: String,
        allowlisted: &'static str,
    },
    #[error("invalid value `{value}` for metric label key `{key}`")]
    InvalidLabelValue { key: &'static str, value: String },
    #[error("duplicate metric label key `{key}`")]
    DuplicateLabelKey { key: &'static str },
    #[error("too many metric labels: observed {observed}, max {max}")]
    TooManyLabels { observed: usize, max: usize },
}

#[macro_export]
macro_rules! metric_label_set {
    () => {
        ::core::result::Result::Ok($crate::metrics::label_policy::MetricLabelSet::new())
    };
    ($($label_value:expr),+ $(,)?) => {{
        (|| -> ::core::result::Result<
            $crate::metrics::label_policy::MetricLabelSet,
            $crate::metrics::label_policy::MetricLabelPolicyError,
        > {
            let mut labels = $crate::metrics::label_policy::MetricLabelSet::new();
            $(
                labels.insert($crate::metrics::label_policy::MetricLabel::new($label_value))?;
            )+
            ::core::result::Result::Ok(labels)
        })()
    }};
}

#[cfg(test)]
mod tests {
    use super::{
        is_forbidden_dynamic_label_key, parse_external_label, ComponentLabel,
        DecodeErrorClassLabel, LatencyStageLabel, MetricLabel, MetricLabelPolicyError,
        MetricLabelSet, MetricLabelValue, RuntimeStateLabel, TransportKindLabel,
    };

    #[test]
    fn external_label_parser_rejects_dynamic_label_classes() {
        let err = parse_external_label("session_id", "abc123").expect_err("should reject key");
        assert!(matches!(
            err,
            MetricLabelPolicyError::ForbiddenDynamicLabelKey { .. }
        ));

        let err = parse_external_label("trace_id", "f8a2e9").expect_err("should reject key");
        assert!(matches!(
            err,
            MetricLabelPolicyError::ForbiddenDynamicLabelKey { .. }
        ));

        assert!(is_forbidden_dynamic_label_key("correlation_id"));
        assert!(is_forbidden_dynamic_label_key("workspace_id"));
    }

    #[test]
    fn external_label_parser_accepts_allowlisted_key_value_pairs() {
        let label = parse_external_label("transport_kind", "quic").expect("allowlisted label");
        assert_eq!(
            label,
            MetricLabel::new(MetricLabelValue::TransportKind(TransportKindLabel::Quic))
        );

        let label =
            parse_external_label("decode_error_class", "internal").expect("allowlisted label");
        assert_eq!(
            label,
            MetricLabel::new(MetricLabelValue::DecodeErrorClass(
                DecodeErrorClassLabel::Internal
            ))
        );
    }

    #[test]
    fn label_set_renders_deterministic_sorted_prometheus_fragment() {
        let mut labels = MetricLabelSet::new();
        labels
            .insert(MetricLabel::new(MetricLabelValue::State(
                RuntimeStateLabel::Degraded,
            )))
            .expect("insert state");
        labels
            .insert(MetricLabel::new(MetricLabelValue::Component(
                ComponentLabel::Introspection,
            )))
            .expect("insert component");
        labels
            .insert(MetricLabel::new(MetricLabelValue::LatencyStage(
                LatencyStageLabel::Queue,
            )))
            .expect("insert latency stage");

        assert_eq!(
            labels.render_prometheus_fragment(),
            "{component=\"introspection\",state=\"degraded\",latency_stage=\"queue\"}"
        );
    }
}

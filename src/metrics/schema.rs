#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetricType {
    Counter,
    Gauge,
}

impl MetricType {
    pub const fn as_prometheus_type(self) -> &'static str {
        match self {
            Self::Counter => "counter",
            Self::Gauge => "gauge",
        }
    }
}

pub const OBSERVABILITY_SCHEMA_VERSION: u64 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetricKey {
    MetricsExporterUp,
    ObservabilitySchemaVersion,
    TransportQuicConnectTotal,
    TransportQuicSendTotal,
    TransportQuicRecvTotal,
    TransportWsConnectTotal,
    TransportWsSendTotal,
    TransportWsRecvTotal,
    PersistenceCommitTotal,
    PersistenceQueueOverflowTotal,
    PersistenceReplayStartedTotal,
    PersistenceReplayTimeoutTotal,
    DecodeSuccessTotal,
    DecodeErrorMalformedTotal,
    DecodeErrorUnsupportedVersionTotal,
    DecodeErrorLimitExceededTotal,
    DecodeErrorInternalTotal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MetricDescriptor {
    pub key: MetricKey,
    pub name: &'static str,
    pub help: &'static str,
    pub metric_type: MetricType,
}

pub const METRIC_DESCRIPTORS: &[MetricDescriptor] = &[
    MetricDescriptor {
        key: MetricKey::MetricsExporterUp,
        name: "grip_metrics_exporter_up",
        help: "Runtime metrics exporter health.",
        metric_type: MetricType::Gauge,
    },
    MetricDescriptor {
        key: MetricKey::ObservabilitySchemaVersion,
        name: "grip_observability_schema_version",
        help: "Version of the exported observability metrics schema.",
        metric_type: MetricType::Gauge,
    },
    MetricDescriptor {
        key: MetricKey::TransportQuicConnectTotal,
        name: "grip_transport_quic_connect_total",
        help: "Total successful QUIC transport connect operations.",
        metric_type: MetricType::Counter,
    },
    MetricDescriptor {
        key: MetricKey::TransportQuicSendTotal,
        name: "grip_transport_quic_send_total",
        help: "Total successful QUIC transport send operations.",
        metric_type: MetricType::Counter,
    },
    MetricDescriptor {
        key: MetricKey::TransportQuicRecvTotal,
        name: "grip_transport_quic_recv_total",
        help: "Total successful QUIC transport recv operations.",
        metric_type: MetricType::Counter,
    },
    MetricDescriptor {
        key: MetricKey::TransportWsConnectTotal,
        name: "grip_transport_ws_connect_total",
        help: "Total successful WebSocket transport connect operations.",
        metric_type: MetricType::Counter,
    },
    MetricDescriptor {
        key: MetricKey::TransportWsSendTotal,
        name: "grip_transport_ws_send_total",
        help: "Total successful WebSocket transport send operations.",
        metric_type: MetricType::Counter,
    },
    MetricDescriptor {
        key: MetricKey::TransportWsRecvTotal,
        name: "grip_transport_ws_recv_total",
        help: "Total successful WebSocket transport recv operations.",
        metric_type: MetricType::Counter,
    },
    MetricDescriptor {
        key: MetricKey::PersistenceCommitTotal,
        name: "grip_persistence_commit_total",
        help: "Total persistence commits applied by the write actor.",
        metric_type: MetricType::Counter,
    },
    MetricDescriptor {
        key: MetricKey::PersistenceQueueOverflowTotal,
        name: "grip_persistence_queue_overflow_total",
        help: "Total persistence queue overflow rejections.",
        metric_type: MetricType::Counter,
    },
    MetricDescriptor {
        key: MetricKey::PersistenceReplayStartedTotal,
        name: "grip_persistence_replay_started_total",
        help: "Total replay streams started by persistence.",
        metric_type: MetricType::Counter,
    },
    MetricDescriptor {
        key: MetricKey::PersistenceReplayTimeoutTotal,
        name: "grip_persistence_replay_timeout_total",
        help: "Total replay chunk send timeouts.",
        metric_type: MetricType::Counter,
    },
    MetricDescriptor {
        key: MetricKey::DecodeSuccessTotal,
        name: "grip_decode_success_total",
        help: "Total successful introspection decode operations.",
        metric_type: MetricType::Counter,
    },
    MetricDescriptor {
        key: MetricKey::DecodeErrorMalformedTotal,
        name: "grip_decode_error_malformed_total",
        help: "Total introspection decode failures classed as malformed.",
        metric_type: MetricType::Counter,
    },
    MetricDescriptor {
        key: MetricKey::DecodeErrorUnsupportedVersionTotal,
        name: "grip_decode_error_unsupported_version_total",
        help: "Total introspection decode failures classed as unsupported version.",
        metric_type: MetricType::Counter,
    },
    MetricDescriptor {
        key: MetricKey::DecodeErrorLimitExceededTotal,
        name: "grip_decode_error_limit_exceeded_total",
        help: "Total introspection decode failures classed as limit exceeded.",
        metric_type: MetricType::Counter,
    },
    MetricDescriptor {
        key: MetricKey::DecodeErrorInternalTotal,
        name: "grip_decode_error_internal_total",
        help: "Total introspection decode failures classed as internal.",
        metric_type: MetricType::Counter,
    },
];

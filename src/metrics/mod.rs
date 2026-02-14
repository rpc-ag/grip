pub mod schema;

use crate::metrics::schema::{MetricKey, METRIC_DESCRIPTORS, OBSERVABILITY_SCHEMA_VERSION};
use axum::http::header;
use axum::response::IntoResponse;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;

#[derive(Debug, Default)]
pub struct RuntimeMetrics {
    transport_quic_connect_total: AtomicU64,
    transport_quic_send_total: AtomicU64,
    transport_quic_recv_total: AtomicU64,
    transport_ws_connect_total: AtomicU64,
    transport_ws_send_total: AtomicU64,
    transport_ws_recv_total: AtomicU64,
    persistence_commit_total: AtomicU64,
    persistence_queue_overflow_total: AtomicU64,
    persistence_replay_started_total: AtomicU64,
    persistence_replay_timeout_total: AtomicU64,
    decode_success_total: AtomicU64,
    decode_error_malformed_total: AtomicU64,
    decode_error_unsupported_version_total: AtomicU64,
    decode_error_limit_exceeded_total: AtomicU64,
    decode_error_internal_total: AtomicU64,
}

impl RuntimeMetrics {
    pub fn inc_transport_quic_connect_total(&self) {
        self.transport_quic_connect_total
            .fetch_add(1, Ordering::Relaxed);
    }

    pub fn inc_transport_quic_send_total(&self) {
        self.transport_quic_send_total
            .fetch_add(1, Ordering::Relaxed);
    }

    pub fn inc_transport_quic_recv_total(&self) {
        self.transport_quic_recv_total
            .fetch_add(1, Ordering::Relaxed);
    }

    pub fn inc_transport_ws_connect_total(&self) {
        self.transport_ws_connect_total
            .fetch_add(1, Ordering::Relaxed);
    }

    pub fn inc_transport_ws_send_total(&self) {
        self.transport_ws_send_total.fetch_add(1, Ordering::Relaxed);
    }

    pub fn inc_transport_ws_recv_total(&self) {
        self.transport_ws_recv_total.fetch_add(1, Ordering::Relaxed);
    }

    pub fn add_persistence_commit_total(&self, value: u64) {
        self.persistence_commit_total
            .fetch_add(value, Ordering::Relaxed);
    }

    pub fn inc_persistence_queue_overflow_total(&self) {
        self.persistence_queue_overflow_total
            .fetch_add(1, Ordering::Relaxed);
    }

    pub fn inc_persistence_replay_started_total(&self) {
        self.persistence_replay_started_total
            .fetch_add(1, Ordering::Relaxed);
    }

    pub fn inc_persistence_replay_timeout_total(&self) {
        self.persistence_replay_timeout_total
            .fetch_add(1, Ordering::Relaxed);
    }

    pub fn inc_decode_success_total(&self) {
        self.decode_success_total.fetch_add(1, Ordering::Relaxed);
    }

    pub fn inc_decode_error_malformed_total(&self) {
        self.decode_error_malformed_total
            .fetch_add(1, Ordering::Relaxed);
    }

    pub fn inc_decode_error_unsupported_version_total(&self) {
        self.decode_error_unsupported_version_total
            .fetch_add(1, Ordering::Relaxed);
    }

    pub fn inc_decode_error_limit_exceeded_total(&self) {
        self.decode_error_limit_exceeded_total
            .fetch_add(1, Ordering::Relaxed);
    }

    pub fn inc_decode_error_internal_total(&self) {
        self.decode_error_internal_total
            .fetch_add(1, Ordering::Relaxed);
    }

    pub fn render_prometheus(&self) -> String {
        let mut output = String::with_capacity(4096);
        for descriptor in METRIC_DESCRIPTORS {
            output.push_str("# HELP ");
            output.push_str(descriptor.name);
            output.push(' ');
            output.push_str(descriptor.help);
            output.push('\n');
            output.push_str("# TYPE ");
            output.push_str(descriptor.name);
            output.push(' ');
            output.push_str(descriptor.metric_type.as_prometheus_type());
            output.push('\n');
            output.push_str(descriptor.name);
            output.push(' ');
            output.push_str(&self.value_for(descriptor.key).to_string());
            output.push('\n');
        }
        output
    }

    fn value_for(&self, key: MetricKey) -> u64 {
        match key {
            MetricKey::MetricsExporterUp => 1,
            MetricKey::ObservabilitySchemaVersion => OBSERVABILITY_SCHEMA_VERSION,
            MetricKey::TransportQuicConnectTotal => {
                self.transport_quic_connect_total.load(Ordering::Relaxed)
            }
            MetricKey::TransportQuicSendTotal => {
                self.transport_quic_send_total.load(Ordering::Relaxed)
            }
            MetricKey::TransportQuicRecvTotal => {
                self.transport_quic_recv_total.load(Ordering::Relaxed)
            }
            MetricKey::TransportWsConnectTotal => {
                self.transport_ws_connect_total.load(Ordering::Relaxed)
            }
            MetricKey::TransportWsSendTotal => self.transport_ws_send_total.load(Ordering::Relaxed),
            MetricKey::TransportWsRecvTotal => self.transport_ws_recv_total.load(Ordering::Relaxed),
            MetricKey::PersistenceCommitTotal => {
                self.persistence_commit_total.load(Ordering::Relaxed)
            }
            MetricKey::PersistenceQueueOverflowTotal => self
                .persistence_queue_overflow_total
                .load(Ordering::Relaxed),
            MetricKey::PersistenceReplayStartedTotal => self
                .persistence_replay_started_total
                .load(Ordering::Relaxed),
            MetricKey::PersistenceReplayTimeoutTotal => self
                .persistence_replay_timeout_total
                .load(Ordering::Relaxed),
            MetricKey::DecodeSuccessTotal => self.decode_success_total.load(Ordering::Relaxed),
            MetricKey::DecodeErrorMalformedTotal => {
                self.decode_error_malformed_total.load(Ordering::Relaxed)
            }
            MetricKey::DecodeErrorUnsupportedVersionTotal => self
                .decode_error_unsupported_version_total
                .load(Ordering::Relaxed),
            MetricKey::DecodeErrorLimitExceededTotal => self
                .decode_error_limit_exceeded_total
                .load(Ordering::Relaxed),
            MetricKey::DecodeErrorInternalTotal => {
                self.decode_error_internal_total.load(Ordering::Relaxed)
            }
        }
    }
}

static RUNTIME_METRICS: OnceLock<RuntimeMetrics> = OnceLock::new();

pub fn runtime_metrics() -> &'static RuntimeMetrics {
    RUNTIME_METRICS.get_or_init(RuntimeMetrics::default)
}

pub async fn metrics_handler() -> impl IntoResponse {
    (
        [(
            header::CONTENT_TYPE,
            "text/plain; version=0.0.4; charset=utf-8",
        )],
        runtime_metrics().render_prometheus(),
    )
}

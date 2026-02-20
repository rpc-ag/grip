pub mod label_policy;
pub mod latency_attribution;
pub mod persistence_latency;
pub mod schema;

use crate::metrics::latency_attribution::{
    LatencyAttributionError, LatencyAttributionPipeline, LatencyAttributionSample,
    DEFAULT_LATENCY_BUCKET_BOUNDS_MS,
};
use crate::metrics::persistence_latency::{PersistenceLatencyError, PersistenceLatencyPipeline};
use crate::metrics::schema::{MetricKey, METRIC_DESCRIPTORS, OBSERVABILITY_SCHEMA_VERSION};
use axum::http::header;
use axum::response::IntoResponse;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

#[derive(Debug, Default)]
pub struct RuntimeMetrics {
    transport_quic_connect_total: AtomicU64,
    transport_quic_send_total: AtomicU64,
    transport_quic_recv_total: AtomicU64,
    transport_quic_drop_total: AtomicU64,
    transport_ws_connect_total: AtomicU64,
    transport_ws_send_total: AtomicU64,
    transport_ws_recv_total: AtomicU64,
    transport_ws_drop_total: AtomicU64,
    persistence_commit_total: AtomicU64,
    persistence_queue_depth: AtomicU64,
    persistence_queue_depth_peak: AtomicU64,
    persistence_queue_overflow_total: AtomicU64,
    persistence_replay_started_total: AtomicU64,
    persistence_replay_timeout_total: AtomicU64,
    reconnect_retry_total: AtomicU64,
    reconnect_needs_attention_total: AtomicU64,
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

    pub fn inc_transport_quic_drop_total(&self) {
        self.transport_quic_drop_total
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

    pub fn inc_transport_ws_drop_total(&self) {
        self.transport_ws_drop_total.fetch_add(1, Ordering::Relaxed);
    }

    pub fn add_persistence_commit_total(&self, value: u64) {
        self.persistence_commit_total
            .fetch_add(value, Ordering::Relaxed);
    }

    pub fn set_persistence_queue_depth(&self, depth: u64) {
        self.persistence_queue_depth.store(depth, Ordering::Relaxed);
        let mut observed_peak = self.persistence_queue_depth_peak.load(Ordering::Relaxed);
        while depth > observed_peak {
            match self.persistence_queue_depth_peak.compare_exchange_weak(
                observed_peak,
                depth,
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => break,
                Err(actual_peak) => observed_peak = actual_peak,
            }
        }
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

    pub fn inc_reconnect_retry_total(&self) {
        self.reconnect_retry_total.fetch_add(1, Ordering::Relaxed);
    }

    pub fn inc_reconnect_needs_attention_total(&self) {
        self.reconnect_needs_attention_total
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
            MetricKey::TransportQuicDropTotal => {
                self.transport_quic_drop_total.load(Ordering::Relaxed)
            }
            MetricKey::TransportWsConnectTotal => {
                self.transport_ws_connect_total.load(Ordering::Relaxed)
            }
            MetricKey::TransportWsSendTotal => self.transport_ws_send_total.load(Ordering::Relaxed),
            MetricKey::TransportWsRecvTotal => self.transport_ws_recv_total.load(Ordering::Relaxed),
            MetricKey::TransportWsDropTotal => self.transport_ws_drop_total.load(Ordering::Relaxed),
            MetricKey::PersistenceCommitTotal => {
                self.persistence_commit_total.load(Ordering::Relaxed)
            }
            MetricKey::PersistenceQueueDepth => {
                self.persistence_queue_depth.load(Ordering::Relaxed)
            }
            MetricKey::PersistenceQueueDepthPeak => {
                self.persistence_queue_depth_peak.load(Ordering::Relaxed)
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
            MetricKey::ReconnectRetryTotal => self.reconnect_retry_total.load(Ordering::Relaxed),
            MetricKey::ReconnectNeedsAttentionTotal => {
                self.reconnect_needs_attention_total.load(Ordering::Relaxed)
            }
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
static LATENCY_ATTRIBUTION_PIPELINE: OnceLock<
    Result<Mutex<LatencyAttributionPipeline>, LatencyAttributionError>,
> = OnceLock::new();
static PERSISTENCE_LATENCY_PIPELINE: OnceLock<
    Result<Mutex<PersistenceLatencyPipeline>, PersistenceLatencyError>,
> = OnceLock::new();
static UI_REQUESTS_TOTAL: OnceLock<Mutex<BTreeMap<(String, u16), u64>>> = OnceLock::new();
static UI_ACTIONS_TOTAL: OnceLock<Mutex<BTreeMap<(String, u16), u64>>> = OnceLock::new();

pub fn runtime_metrics() -> &'static RuntimeMetrics {
    RUNTIME_METRICS.get_or_init(RuntimeMetrics::default)
}

pub fn record_ui_request_metric(route: &str, status: u16) {
    let counters = ui_requests_total_state();
    let mut guard = match counters.lock() {
        Ok(value) => value,
        Err(poisoned) => poisoned.into_inner(),
    };
    *guard.entry((route.to_string(), status)).or_insert(0) += 1;
}

pub fn record_ui_action_metric(action: &str, status: u16) {
    let counters = ui_actions_total_state();
    let mut guard = match counters.lock() {
        Ok(value) => value,
        Err(poisoned) => poisoned.into_inner(),
    };
    *guard.entry((action.to_string(), status)).or_insert(0) += 1;
}

pub fn record_latency_attribution_sample(
    sample: LatencyAttributionSample,
) -> Result<(), LatencyAttributionError> {
    let pipeline_state = latency_attribution_pipeline_state();
    let pipeline_mutex = match pipeline_state {
        Ok(value) => value,
        Err(error) => return Err(error.clone()),
    };

    let mut pipeline = match pipeline_mutex.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    pipeline.record(sample);
    Ok(())
}

pub fn record_persistence_commit_latency(latency: Duration) -> Result<(), PersistenceLatencyError> {
    let pipeline_state = persistence_latency_pipeline_state();
    let pipeline_mutex = match pipeline_state {
        Ok(value) => value,
        Err(error) => return Err(error.clone()),
    };

    let mut pipeline = match pipeline_mutex.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    pipeline.record_commit_ms(duration_to_millis_u64(latency));
    Ok(())
}

pub fn record_persistence_replay_start_to_first_byte_latency(
    latency: Duration,
) -> Result<(), PersistenceLatencyError> {
    let pipeline_state = persistence_latency_pipeline_state();
    let pipeline_mutex = match pipeline_state {
        Ok(value) => value,
        Err(error) => return Err(error.clone()),
    };

    let mut pipeline = match pipeline_mutex.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    pipeline.record_replay_start_to_first_byte_ms(duration_to_millis_u64(latency));
    Ok(())
}

pub async fn metrics_handler() -> impl IntoResponse {
    let mut payload = runtime_metrics().render_prometheus();
    let latency_metrics = render_latency_attribution_metrics();
    if !latency_metrics.is_empty() {
        if !payload.ends_with('\n') {
            payload.push('\n');
        }
        payload.push_str(&latency_metrics);
    }
    let persistence_latency_metrics = render_persistence_latency_metrics();
    if !persistence_latency_metrics.is_empty() {
        if !payload.ends_with('\n') {
            payload.push('\n');
        }
        payload.push_str(&persistence_latency_metrics);
    }
    let ui_metrics = render_ui_metrics();
    if !ui_metrics.is_empty() {
        if !payload.ends_with('\n') {
            payload.push('\n');
        }
        payload.push_str(&ui_metrics);
    }

    (
        [(
            header::CONTENT_TYPE,
            "text/plain; version=0.0.4; charset=utf-8",
        )],
        payload,
    )
}

fn latency_attribution_pipeline_state(
) -> &'static Result<Mutex<LatencyAttributionPipeline>, LatencyAttributionError> {
    LATENCY_ATTRIBUTION_PIPELINE.get_or_init(|| {
        LatencyAttributionPipeline::new(&DEFAULT_LATENCY_BUCKET_BOUNDS_MS).map(Mutex::new)
    })
}

fn persistence_latency_pipeline_state(
) -> &'static Result<Mutex<PersistenceLatencyPipeline>, PersistenceLatencyError> {
    PERSISTENCE_LATENCY_PIPELINE
        .get_or_init(|| PersistenceLatencyPipeline::with_default_bounds().map(Mutex::new))
}

fn render_latency_attribution_metrics() -> String {
    match latency_attribution_pipeline_state() {
        Ok(pipeline_mutex) => {
            let pipeline = match pipeline_mutex.lock() {
                Ok(guard) => guard,
                Err(poisoned) => poisoned.into_inner(),
            };
            match pipeline.render_prometheus() {
                Ok(rendered) => rendered,
                Err(error) => format!("# grip_latency_attribution_render_error {error}\n"),
            }
        }
        Err(error) => format!("# grip_latency_attribution_init_error {error}\n"),
    }
}

fn render_persistence_latency_metrics() -> String {
    match persistence_latency_pipeline_state() {
        Ok(pipeline_mutex) => {
            let pipeline = match pipeline_mutex.lock() {
                Ok(guard) => guard,
                Err(poisoned) => poisoned.into_inner(),
            };
            pipeline.render_prometheus()
        }
        Err(error) => format!("# grip_persistence_latency_init_error {error}\n"),
    }
}

fn ui_requests_total_state() -> &'static Mutex<BTreeMap<(String, u16), u64>> {
    UI_REQUESTS_TOTAL.get_or_init(|| Mutex::new(BTreeMap::new()))
}

fn ui_actions_total_state() -> &'static Mutex<BTreeMap<(String, u16), u64>> {
    UI_ACTIONS_TOTAL.get_or_init(|| Mutex::new(BTreeMap::new()))
}

fn render_ui_metrics() -> String {
    let requests_snapshot = {
        let counters = ui_requests_total_state();
        let guard = match counters.lock() {
            Ok(value) => value,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.clone()
    };
    let actions_snapshot = {
        let counters = ui_actions_total_state();
        let guard = match counters.lock() {
            Ok(value) => value,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.clone()
    };

    let mut output = String::new();
    output.push_str("# HELP ui_requests_total Total UI API requests by route and status.\n");
    output.push_str("# TYPE ui_requests_total counter\n");
    for ((route, status), count) in requests_snapshot {
        output.push_str("ui_requests_total{route=\"");
        output.push_str(&prometheus_label_escape(&route));
        output.push_str("\",status=\"");
        output.push_str(&status.to_string());
        output.push_str("\"} ");
        output.push_str(&count.to_string());
        output.push('\n');
    }
    output.push_str("# HELP ui_actions_total Total UI actions by action and status.\n");
    output.push_str("# TYPE ui_actions_total counter\n");
    for ((action, status), count) in actions_snapshot {
        output.push_str("ui_actions_total{action=\"");
        output.push_str(&prometheus_label_escape(&action));
        output.push_str("\",status=\"");
        output.push_str(&status.to_string());
        output.push_str("\"} ");
        output.push_str(&count.to_string());
        output.push('\n');
    }

    output
}

fn prometheus_label_escape(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

fn duration_to_millis_u64(value: Duration) -> u64 {
    value.as_millis().min(u128::from(u64::MAX)) as u64
}

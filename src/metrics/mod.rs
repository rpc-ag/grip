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

    pub fn render_prometheus(&self) -> String {
        let metrics = [
            (
                "grip_transport_quic_connect_total",
                "Total successful QUIC transport connect operations.",
                self.transport_quic_connect_total.load(Ordering::Relaxed),
            ),
            (
                "grip_transport_quic_send_total",
                "Total successful QUIC transport send operations.",
                self.transport_quic_send_total.load(Ordering::Relaxed),
            ),
            (
                "grip_transport_quic_recv_total",
                "Total successful QUIC transport recv operations.",
                self.transport_quic_recv_total.load(Ordering::Relaxed),
            ),
            (
                "grip_transport_ws_connect_total",
                "Total successful WebSocket transport connect operations.",
                self.transport_ws_connect_total.load(Ordering::Relaxed),
            ),
            (
                "grip_transport_ws_send_total",
                "Total successful WebSocket transport send operations.",
                self.transport_ws_send_total.load(Ordering::Relaxed),
            ),
            (
                "grip_transport_ws_recv_total",
                "Total successful WebSocket transport recv operations.",
                self.transport_ws_recv_total.load(Ordering::Relaxed),
            ),
            (
                "grip_persistence_commit_total",
                "Total persistence commits applied by the write actor.",
                self.persistence_commit_total.load(Ordering::Relaxed),
            ),
            (
                "grip_persistence_queue_overflow_total",
                "Total persistence queue overflow rejections.",
                self.persistence_queue_overflow_total
                    .load(Ordering::Relaxed),
            ),
            (
                "grip_persistence_replay_started_total",
                "Total replay streams started by persistence.",
                self.persistence_replay_started_total
                    .load(Ordering::Relaxed),
            ),
            (
                "grip_persistence_replay_timeout_total",
                "Total replay chunk send timeouts.",
                self.persistence_replay_timeout_total
                    .load(Ordering::Relaxed),
            ),
        ];

        let mut output = String::with_capacity(2048);
        output.push_str("# HELP grip_metrics_exporter_up Runtime metrics exporter health.\n");
        output.push_str("# TYPE grip_metrics_exporter_up gauge\n");
        output.push_str("grip_metrics_exporter_up 1\n");

        for (name, help, value) in metrics {
            output.push_str("# HELP ");
            output.push_str(name);
            output.push(' ');
            output.push_str(help);
            output.push('\n');
            output.push_str("# TYPE ");
            output.push_str(name);
            output.push_str(" counter\n");
            output.push_str(name);
            output.push(' ');
            output.push_str(&value.to_string());
            output.push('\n');
        }

        output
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

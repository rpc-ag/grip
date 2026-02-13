use axum::http::StatusCode;
use serde::Serialize;

pub const OVERLOAD_API_VERSION: &str = "v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverloadBoundary {
    Ingress,
    Persistence,
    Replay,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverloadResponseMapping {
    pub boundary: OverloadBoundary,
    pub status_code: StatusCode,
    pub error_code: &'static str,
    pub help: &'static str,
}

pub fn mapping_for_boundary(boundary: OverloadBoundary) -> OverloadResponseMapping {
    match boundary {
        OverloadBoundary::Ingress => OverloadResponseMapping {
            boundary,
            status_code: StatusCode::SERVICE_UNAVAILABLE,
            error_code: "INGRESS_OVERLOAD",
            help: "Ingress is saturated. Reduce request burst or retry with backoff.",
        },
        OverloadBoundary::Persistence => OverloadResponseMapping {
            boundary,
            status_code: StatusCode::TOO_MANY_REQUESTS,
            error_code: "PERSISTENCE_QUEUE_OVERFLOW",
            help: "Persistence write queue is full. Slow producers or increase queue capacity.",
        },
        OverloadBoundary::Replay => OverloadResponseMapping {
            boundary,
            status_code: StatusCode::SERVICE_UNAVAILABLE,
            error_code: "REPLAY_BACKPRESSURE_TIMEOUT",
            help:
                "Replay delivery is backpressured. Retry replay with smaller window or lower rate.",
        },
    }
}

#[derive(Debug, Serialize)]
pub struct OverloadEnvelope {
    pub api_version: &'static str,
    pub error: OverloadBody,
}

#[derive(Debug, Serialize)]
pub struct OverloadBody {
    pub code: &'static str,
    pub message: String,
    pub help: &'static str,
}

impl OverloadEnvelope {
    pub fn from_mapping(mapping: OverloadResponseMapping, message: impl Into<String>) -> Self {
        Self {
            api_version: OVERLOAD_API_VERSION,
            error: OverloadBody {
                code: mapping.error_code,
                message: message.into(),
                help: mapping.help,
            },
        }
    }
}

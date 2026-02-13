use crate::overload::{mapping_for_boundary, OverloadBoundary, OverloadEnvelope};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;
use std::collections::HashMap;

pub const INGRESS_API_VERSION: &str = "v1";
pub const INGRESS_OFFLINE_CODE: &str = "INGRESS_TUNNEL_OFFLINE";
pub const INGRESS_OFFLINE_HELP: &str =
    "Reconnect the agent backing this tunnel, then retry the request.";
pub const INGRESS_OVERLOAD_CODE: &str = "INGRESS_OVERLOAD";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TunnelAvailability {
    Online,
    Offline { reason: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteTarget {
    pub tunnel_id: String,
    pub destination_port: u16,
    pub availability: TunnelAvailability,
}

impl RouteTarget {
    pub fn online(tunnel_id: impl Into<String>, destination_port: u16) -> Self {
        Self {
            tunnel_id: tunnel_id.into(),
            destination_port,
            availability: TunnelAvailability::Online,
        }
    }

    pub fn offline(
        tunnel_id: impl Into<String>,
        destination_port: u16,
        reason: impl Into<String>,
    ) -> Self {
        Self {
            tunnel_id: tunnel_id.into(),
            destination_port,
            availability: TunnelAvailability::Offline {
                reason: reason.into(),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IngressResolution {
    Online(RouteTarget),
    Offline(IngressUnavailable),
    NotFound,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IngressUnavailable {
    pub tunnel_id: String,
    pub reason: String,
}

impl IngressUnavailable {
    pub fn code(&self) -> &'static str {
        INGRESS_OFFLINE_CODE
    }

    pub fn help(&self) -> &'static str {
        INGRESS_OFFLINE_HELP
    }
}

impl IntoResponse for IngressUnavailable {
    fn into_response(self) -> Response {
        let envelope = IngressUnavailableEnvelope {
            api_version: INGRESS_API_VERSION,
            error: IngressUnavailableBody {
                code: self.code(),
                message: format!("tunnel `{}` is offline: {}", self.tunnel_id, self.reason),
                help: self.help(),
            },
        };

        (StatusCode::SERVICE_UNAVAILABLE, Json(envelope)).into_response()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IngressOverload {
    pub reason: String,
}

impl IngressOverload {
    pub fn new(reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
        }
    }
}

impl IntoResponse for IngressOverload {
    fn into_response(self) -> Response {
        let mapping = mapping_for_boundary(OverloadBoundary::Ingress);
        debug_assert_eq!(mapping.error_code, INGRESS_OVERLOAD_CODE);

        let envelope =
            OverloadEnvelope::from_mapping(mapping, format!("ingress overload: {}", self.reason));
        (mapping.status_code, Json(envelope)).into_response()
    }
}

#[derive(Debug, Serialize)]
pub struct IngressUnavailableEnvelope {
    pub api_version: &'static str,
    pub error: IngressUnavailableBody,
}

#[derive(Debug, Serialize)]
pub struct IngressUnavailableBody {
    pub code: &'static str,
    pub message: String,
    pub help: &'static str,
}

#[derive(Debug, Default)]
pub struct IngressRouter {
    exact_http_routes: Vec<HttpRoute>,
    wildcard_http_routes: Vec<HttpRoute>,
    default_http_route: Option<RouteTarget>,
    tcp_routes: HashMap<u16, RouteTarget>,
}

impl IngressRouter {
    pub fn register_http_exact(
        &mut self,
        host: impl Into<String>,
        path_prefix: impl Into<String>,
        target: RouteTarget,
    ) {
        self.exact_http_routes.push(HttpRoute {
            host: HostMatcher::Exact(canonical_host(&host.into())),
            path_prefix: canonical_path_prefix(path_prefix.into()),
            target,
        });
    }

    pub fn register_http_wildcard(
        &mut self,
        host_wildcard: impl Into<String>,
        path_prefix: impl Into<String>,
        target: RouteTarget,
    ) {
        self.wildcard_http_routes.push(HttpRoute {
            host: HostMatcher::WildcardSuffix(canonical_wildcard_suffix(host_wildcard.into())),
            path_prefix: canonical_path_prefix(path_prefix.into()),
            target,
        });
    }

    pub fn set_http_default(&mut self, target: RouteTarget) {
        self.default_http_route = Some(target);
    }

    pub fn register_tcp(&mut self, external_port: u16, target: RouteTarget) {
        self.tcp_routes.insert(external_port, target);
    }

    pub fn resolve_http(&self, host: &str, path: &str) -> IngressResolution {
        let host = canonical_host(host);
        let path = canonical_request_path(path);

        if let Some(route) = best_http_route(&self.exact_http_routes, &host, &path) {
            return route_target_to_resolution(route.target.clone());
        }

        if let Some(route) = best_http_route(&self.wildcard_http_routes, &host, &path) {
            return route_target_to_resolution(route.target.clone());
        }

        match self.default_http_route.clone() {
            Some(target) => route_target_to_resolution(target),
            None => IngressResolution::NotFound,
        }
    }

    pub fn resolve_tcp(&self, external_port: u16) -> IngressResolution {
        match self.tcp_routes.get(&external_port).cloned() {
            Some(target) => route_target_to_resolution(target),
            None => IngressResolution::NotFound,
        }
    }
}

fn route_target_to_resolution(target: RouteTarget) -> IngressResolution {
    match target.availability {
        TunnelAvailability::Online => IngressResolution::Online(target),
        TunnelAvailability::Offline { reason } => IngressResolution::Offline(IngressUnavailable {
            tunnel_id: target.tunnel_id,
            reason,
        }),
    }
}

#[derive(Debug, Clone)]
struct HttpRoute {
    host: HostMatcher,
    path_prefix: String,
    target: RouteTarget,
}

#[derive(Debug, Clone)]
enum HostMatcher {
    Exact(String),
    WildcardSuffix(String),
}

impl HostMatcher {
    fn matches(&self, host: &str) -> bool {
        match self {
            Self::Exact(expected) => host == expected,
            Self::WildcardSuffix(suffix) => host != suffix && host.ends_with(&format!(".{suffix}")),
        }
    }
}

fn best_http_route<'a>(routes: &'a [HttpRoute], host: &str, path: &str) -> Option<&'a HttpRoute> {
    routes
        .iter()
        .filter(|route| route.host.matches(host) && path_matches_prefix(path, &route.path_prefix))
        .max_by_key(|route| route.path_prefix.len())
}

fn path_matches_prefix(path: &str, prefix: &str) -> bool {
    if prefix == "/" {
        return true;
    }

    if path == prefix {
        return true;
    }

    path.strip_prefix(prefix)
        .map(|rest| rest.starts_with('/'))
        .unwrap_or(false)
}

fn canonical_host(host: &str) -> String {
    host.trim().trim_end_matches('.').to_ascii_lowercase()
}

fn canonical_wildcard_suffix(host_wildcard: String) -> String {
    let canonical = canonical_host(&host_wildcard);
    canonical
        .strip_prefix("*.")
        .unwrap_or(canonical.as_str())
        .to_string()
}

fn canonical_path_prefix(path_prefix: String) -> String {
    canonical_request_path(&path_prefix)
}

fn canonical_request_path(path: &str) -> String {
    if path.is_empty() {
        "/".to_string()
    } else if path.starts_with('/') {
        path.to_string()
    } else {
        format!("/{path}")
    }
}

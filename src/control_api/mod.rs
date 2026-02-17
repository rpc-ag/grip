use crate::domain::control_plane_idempotency::{
    ControlPlaneIdempotencyError, ControlPlaneIdempotencyStore, ControlPlaneResponse,
};
use crate::domain::id::RequestId;
use crate::endpoint_policy::{
    self, EndpointAuditAction, EndpointAuditEvent, EndpointPolicyError, ExistingEndpoint,
};
use axum::extract::OriginalUri;
use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::{body::Bytes, Json, Router};
use miette::Diagnostic;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;
use subtle::ConstantTimeEq;
use thiserror::Error;
use ulid::Ulid;

pub const API_VERSION: &str = "v1";
const IDEMPOTENCY_KEY_HEADER: &str = "Idempotency-Key";
const DEFAULT_TUNNEL_FORWARD_HOST: &str = "127.0.0.1";
const DEFAULT_TUNNEL_BASE_DOMAIN: &str = "grip.local";

#[derive(Clone)]
pub struct ControlApiState {
    store: Arc<Mutex<ControlStore>>,
    tunnel_forward_host: String,
    tunnel_base_domain: String,
}

impl ControlApiState {
    pub fn with_seed_tokens<I>(tokens: I) -> Self
    where
        I: IntoIterator<Item = SeedToken>,
    {
        Self::with_seed_tokens_and_routing(
            tokens,
            DEFAULT_TUNNEL_FORWARD_HOST,
            DEFAULT_TUNNEL_BASE_DOMAIN,
        )
    }

    pub fn with_seed_tokens_and_forward_host<I>(
        tokens: I,
        tunnel_forward_host: impl Into<String>,
    ) -> Self
    where
        I: IntoIterator<Item = SeedToken>,
    {
        Self::with_seed_tokens_and_routing(tokens, tunnel_forward_host, DEFAULT_TUNNEL_BASE_DOMAIN)
    }

    pub fn with_seed_tokens_and_routing<I>(
        tokens: I,
        tunnel_forward_host: impl Into<String>,
        tunnel_base_domain: impl Into<String>,
    ) -> Self
    where
        I: IntoIterator<Item = SeedToken>,
    {
        Self::with_seed_token_records_and_routing(
            tokens.into_iter().map(SeedTokenRecord::from),
            tunnel_forward_host,
            tunnel_base_domain,
        )
    }

    pub fn with_seed_token_records<I>(tokens: I) -> Self
    where
        I: IntoIterator<Item = SeedTokenRecord>,
    {
        Self::with_seed_token_records_and_routing(
            tokens,
            DEFAULT_TUNNEL_FORWARD_HOST,
            DEFAULT_TUNNEL_BASE_DOMAIN,
        )
    }

    pub fn with_seed_token_records_and_forward_host<I>(
        tokens: I,
        tunnel_forward_host: impl Into<String>,
    ) -> Self
    where
        I: IntoIterator<Item = SeedTokenRecord>,
    {
        Self::with_seed_token_records_and_routing(
            tokens,
            tunnel_forward_host,
            DEFAULT_TUNNEL_BASE_DOMAIN,
        )
    }

    pub fn with_seed_token_records_and_routing<I>(
        tokens: I,
        tunnel_forward_host: impl Into<String>,
        tunnel_base_domain: impl Into<String>,
    ) -> Self
    where
        I: IntoIterator<Item = SeedTokenRecord>,
    {
        let token_records = tokens
            .into_iter()
            .map(|token| TokenRecord {
                owner_id: token.owner_id,
                token_hash: hash_token(&token.token),
                state: token.state,
            })
            .collect();

        Self {
            store: Arc::new(Mutex::new(ControlStore {
                next_request_id: 1,
                tokens: token_records,
                tunnels: HashMap::new(),
                audit_events: Vec::new(),
                idempotency: ControlPlaneIdempotencyStore::default(),
            })),
            tunnel_forward_host: tunnel_forward_host.into(),
            tunnel_base_domain: normalize_tunnel_base_domain(tunnel_base_domain.into()),
        }
    }

    pub fn audit_events(&self) -> Result<Vec<EndpointAuditEvent>, ControlApiError> {
        let store = self
            .store
            .lock()
            .map_err(|_| ControlApiError::StateUnavailable)?;
        Ok(store.audit_events.clone())
    }
}

pub fn router(state: ControlApiState) -> Router {
    Router::new()
        .route(
            "/tunnel/:tunnel_id",
            axum::routing::any(proxy_tunnel_root_request),
        )
        .route(
            "/tunnel/:tunnel_id/",
            axum::routing::any(proxy_tunnel_root_request),
        )
        .route(
            "/tunnel/:tunnel_id/*proxied_path",
            axum::routing::any(proxy_tunnel_path_request),
        )
        .route("/v1/tokens/validate", axum::routing::get(validate_token))
        .route(
            "/v1/tunnels",
            axum::routing::post(create_tunnel).get(list_tunnels),
        )
        .route(
            "/v1/tunnels/:tunnel_id",
            axum::routing::delete(delete_tunnel),
        )
        .fallback(axum::routing::any(proxy_tunnel_subdomain_request))
        .with_state(state)
}

#[derive(Debug, Clone)]
pub struct SeedToken {
    pub owner_id: String,
    pub token: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeedTokenState {
    Active,
    Revoked,
    Expired,
}

#[derive(Debug, Clone)]
pub struct SeedTokenRecord {
    pub owner_id: String,
    pub token: String,
    pub state: SeedTokenState,
}

impl SeedTokenRecord {
    pub fn active(owner_id: impl Into<String>, token: impl Into<String>) -> Self {
        Self {
            owner_id: owner_id.into(),
            token: token.into(),
            state: SeedTokenState::Active,
        }
    }

    pub fn revoked(owner_id: impl Into<String>, token: impl Into<String>) -> Self {
        Self {
            owner_id: owner_id.into(),
            token: token.into(),
            state: SeedTokenState::Revoked,
        }
    }

    pub fn expired(owner_id: impl Into<String>, token: impl Into<String>) -> Self {
        Self {
            owner_id: owner_id.into(),
            token: token.into(),
            state: SeedTokenState::Expired,
        }
    }
}

impl From<SeedToken> for SeedTokenRecord {
    fn from(value: SeedToken) -> Self {
        Self::active(value.owner_id, value.token)
    }
}

#[derive(Debug)]
struct ControlStore {
    next_request_id: u64,
    tokens: Vec<TokenRecord>,
    tunnels: HashMap<String, Tunnel>,
    audit_events: Vec<EndpointAuditEvent>,
    idempotency: ControlPlaneIdempotencyStore,
}

#[derive(Debug)]
struct TokenRecord {
    owner_id: String,
    token_hash: [u8; 32],
    state: SeedTokenState,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TunnelProtocol {
    Http,
    Tcp,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tunnel {
    pub id: String,
    pub owner_id: String,
    pub name: String,
    pub protocol: TunnelProtocol,
    pub destination_port: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateTunnelRequest {
    #[serde(default)]
    pub tunnel_id: Option<String>,
    pub name: String,
    pub protocol: TunnelProtocol,
    pub destination_port: u16,
}

#[derive(Debug, Clone, Serialize)]
pub struct CreateTunnelResponse {
    pub api_version: &'static str,
    pub tunnel: Tunnel,
}

#[derive(Debug, Clone, Serialize)]
pub struct ListTunnelsResponse {
    pub api_version: &'static str,
    pub tunnels: Vec<Tunnel>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ValidateTokenResponse {
    pub api_version: &'static str,
    pub valid: bool,
    pub owner_id: String,
}

#[derive(Debug, Serialize)]
pub struct ControlApiErrorEnvelope {
    pub api_version: &'static str,
    pub error: ControlApiErrorBody,
}

#[derive(Debug, Serialize)]
pub struct ControlApiErrorBody {
    pub code: &'static str,
    pub message: String,
    pub help: &'static str,
}

#[derive(Debug, Error, Diagnostic)]
pub enum ControlApiError {
    #[error("authentication token is missing")]
    #[diagnostic(
        code(grip::control_api::token_missing),
        help("Provide `Authorization: Bearer <token>` in the request.")
    )]
    TokenMissing,
    #[error("authentication token is invalid")]
    #[diagnostic(
        code(grip::control_api::token_invalid),
        help("Re-run login and retry with a valid token.")
    )]
    TokenInvalid,
    #[error("authentication token is revoked")]
    #[diagnostic(
        code(grip::control_api::token_revoked),
        help("Re-authenticate with a non-revoked token.")
    )]
    TokenRevoked,
    #[error("authentication token is expired")]
    #[diagnostic(
        code(grip::control_api::token_expired),
        help("Refresh the token and retry.")
    )]
    TokenExpired,
    #[error("request body validation failed: {0}")]
    #[diagnostic(
        code(grip::control_api::invalid_request),
        help("Fix the invalid request field and retry.")
    )]
    InvalidRequest(&'static str),
    #[error("endpoint name is invalid")]
    #[diagnostic(
        code(grip::control_api::endpoint_name_invalid),
        help("Use lowercase letters, digits, and `-` for endpoint names.")
    )]
    EndpointNameInvalid,
    #[error("endpoint name conflict: `{0}` is already reserved")]
    #[diagnostic(
        code(grip::control_api::endpoint_name_conflict),
        help("Choose a different endpoint name and retry.")
    )]
    EndpointNameConflict(String),
    #[error("tunnel id conflict: `{0}` is already reserved")]
    #[diagnostic(
        code(grip::control_api::tunnel_id_conflict),
        help("Choose a different ULID for `tunnel_id` and retry.")
    )]
    TunnelIdConflict(String),
    #[error("tunnel was not found")]
    #[diagnostic(
        code(grip::control_api::tunnel_not_found),
        help("List tunnels and retry with an existing tunnel id.")
    )]
    TunnelNotFound,
    #[error("owner mismatch for tunnel operation")]
    #[diagnostic(
        code(grip::control_api::owner_mismatch),
        help("Use a token owned by the tunnel owner.")
    )]
    OwnerMismatch,
    #[error("control API state is unavailable")]
    #[diagnostic(
        code(grip::control_api::state_unavailable),
        help("Retry the request; if persistent, restart edge control-plane process.")
    )]
    StateUnavailable,
    #[error("idempotency key is missing for mutating control-plane request")]
    #[diagnostic(
        code(grip::control_api::idempotency_key_missing),
        help(
            "Provide a non-empty `Idempotency-Key` header for POST/DELETE control-plane requests."
        )
    )]
    IdempotencyKeyMissing,
    #[error("idempotency key is invalid")]
    #[diagnostic(
        code(grip::control_api::idempotency_key_invalid),
        help("Provide an ASCII-compatible non-empty `Idempotency-Key` header value.")
    )]
    IdempotencyKeyInvalid,
    #[error("idempotency key payload conflict")]
    #[diagnostic(
        code(grip::control_api::idempotency_payload_conflict),
        help(
            "Reuse the same normalized payload for a given idempotency key or send a new idempotency key for changed intent."
        )
    )]
    IdempotencyPayloadConflict,
    #[error("tunnel protocol does not support HTTP proxy forwarding")]
    #[diagnostic(
        code(grip::control_api::tunnel_protocol_unsupported),
        help("Use an HTTP tunnel and route traffic through `<tunnel-id>.grip.local`.")
    )]
    TunnelProtocolUnsupported,
    #[error("failed to proxy request through tunnel")]
    #[diagnostic(
        code(grip::control_api::tunnel_forward_failed),
        help("Ensure the local destination service is reachable and retry.")
    )]
    TunnelForwardFailed,
}

impl ControlApiError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::TokenMissing => "CONTROL_TOKEN_MISSING",
            Self::TokenInvalid => "CONTROL_TOKEN_INVALID",
            Self::TokenRevoked => "CONTROL_TOKEN_REVOKED",
            Self::TokenExpired => "CONTROL_TOKEN_EXPIRED",
            Self::InvalidRequest(_) => "CONTROL_INVALID_REQUEST",
            Self::EndpointNameInvalid => "CONTROL_ENDPOINT_NAME_INVALID",
            Self::EndpointNameConflict(_) => "CONTROL_ENDPOINT_NAME_CONFLICT",
            Self::TunnelIdConflict(_) => "CONTROL_TUNNEL_ID_CONFLICT",
            Self::TunnelNotFound => "CONTROL_TUNNEL_NOT_FOUND",
            Self::OwnerMismatch => "CONTROL_OWNER_MISMATCH",
            Self::StateUnavailable => "CONTROL_STATE_UNAVAILABLE",
            Self::IdempotencyKeyMissing => "CONTROL_IDEMPOTENCY_KEY_MISSING",
            Self::IdempotencyKeyInvalid => "CONTROL_IDEMPOTENCY_KEY_INVALID",
            Self::IdempotencyPayloadConflict => "CONTROL_IDEMPOTENCY_PAYLOAD_CONFLICT",
            Self::TunnelProtocolUnsupported => "CONTROL_TUNNEL_PROTOCOL_UNSUPPORTED",
            Self::TunnelForwardFailed => "CONTROL_TUNNEL_FORWARD_FAILED",
        }
    }

    pub fn help(&self) -> &'static str {
        match self {
            Self::TokenMissing => "Provide `Authorization: Bearer <token>` in the request.",
            Self::TokenInvalid => "Re-run login and retry with a valid token.",
            Self::TokenRevoked => "Re-authenticate with a non-revoked token.",
            Self::TokenExpired => "Refresh the token and retry.",
            Self::InvalidRequest(_) => "Fix the invalid request field and retry.",
            Self::EndpointNameInvalid => {
                "Use lowercase letters, digits, and `-` for endpoint names."
            }
            Self::EndpointNameConflict(_) => "Choose a different endpoint name and retry.",
            Self::TunnelIdConflict(_) => {
                "Choose a different ULID for `tunnel_id` and retry."
            }
            Self::TunnelNotFound => "List tunnels and retry with an existing tunnel id.",
            Self::OwnerMismatch => "Use a token owned by the tunnel owner.",
            Self::StateUnavailable => {
                "Retry the request; if persistent, restart edge control-plane process."
            }
            Self::IdempotencyKeyMissing => {
                "Provide a non-empty `Idempotency-Key` header for POST/DELETE requests."
            }
            Self::IdempotencyKeyInvalid => {
                "Provide an ASCII-compatible non-empty `Idempotency-Key` value."
            }
            Self::IdempotencyPayloadConflict => {
                "Use the same normalized payload for the same idempotency key, or generate a new key."
            }
            Self::TunnelProtocolUnsupported => {
                "Use an HTTP tunnel and route traffic through `<tunnel-id>.grip.local`."
            }
            Self::TunnelForwardFailed => {
                "Ensure the local destination service is reachable and retry."
            }
        }
    }

    pub fn status_code(&self) -> StatusCode {
        match self {
            Self::TokenMissing | Self::TokenInvalid | Self::TokenRevoked | Self::TokenExpired => {
                StatusCode::UNAUTHORIZED
            }
            Self::InvalidRequest(_) => StatusCode::BAD_REQUEST,
            Self::EndpointNameInvalid => StatusCode::BAD_REQUEST,
            Self::EndpointNameConflict(_) => StatusCode::CONFLICT,
            Self::TunnelIdConflict(_) => StatusCode::CONFLICT,
            Self::TunnelNotFound => StatusCode::NOT_FOUND,
            Self::OwnerMismatch => StatusCode::FORBIDDEN,
            Self::StateUnavailable => StatusCode::SERVICE_UNAVAILABLE,
            Self::IdempotencyKeyMissing | Self::IdempotencyKeyInvalid => StatusCode::BAD_REQUEST,
            Self::IdempotencyPayloadConflict => StatusCode::CONFLICT,
            Self::TunnelProtocolUnsupported => StatusCode::BAD_REQUEST,
            Self::TunnelForwardFailed => StatusCode::BAD_GATEWAY,
        }
    }
}

impl IntoResponse for ControlApiError {
    fn into_response(self) -> Response {
        let status = self.status_code();
        let envelope = ControlApiErrorEnvelope {
            api_version: API_VERSION,
            error: ControlApiErrorBody {
                code: self.code(),
                message: self.to_string(),
                help: self.help(),
            },
        };
        (status, Json(envelope)).into_response()
    }
}

async fn create_tunnel(
    State(state): State<ControlApiState>,
    headers: HeaderMap,
    Json(payload): Json<CreateTunnelRequest>,
) -> Result<Response, ControlApiError> {
    if payload.destination_port == 0 {
        return Err(ControlApiError::InvalidRequest("destination_port"));
    }

    let idempotency_key = idempotency_key(&headers)?;
    let owner_id = authenticate_owner(&state, &headers)?;
    let normalized_payload = normalize_create_tunnel_payload(&owner_id, &payload);
    let now = SystemTime::now();

    let mut store = state
        .store
        .lock()
        .map_err(|_| ControlApiError::StateUnavailable)?;
    let request_id = next_request_id(&mut store)?;

    if let Some(replayed) = store
        .idempotency
        .replay_or_conflict(request_id, idempotency_key, &normalized_payload, now)
        .map_err(map_idempotency_error)?
    {
        return render_idempotent_response(&replayed.response());
    }

    let requested_tunnel_id = normalize_requested_tunnel_id(payload.tunnel_id.as_deref())?;
    if let Some(requested_id) = requested_tunnel_id.as_ref() {
        if let Some(existing_tunnel) = store.tunnels.get(requested_id) {
            if existing_tunnel.owner_id != owner_id {
                return Err(ControlApiError::TunnelIdConflict(requested_id.clone()));
            }
        }
    }

    let existing_endpoints = store
        .tunnels
        .iter()
        .filter(|(tunnel_id, _)| Some((*tunnel_id).as_str()) != requested_tunnel_id.as_deref())
        .map(|(_, tunnel)| ExistingEndpoint {
            canonical_name: &tunnel.name,
            owner_id: &tunnel.owner_id,
        });

    let endpoint_name = match endpoint_policy::enforce_create_policy(
        &payload.name,
        &owner_id,
        existing_endpoints,
    ) {
        Ok(canonical_name) => canonical_name,
        Err(EndpointPolicyError::InvalidName) => return Err(ControlApiError::EndpointNameInvalid),
        Err(EndpointPolicyError::NameConflict {
            canonical_name,
            existing_owner_id,
            ownership_mismatch,
        }) => {
            if ownership_mismatch {
                store
                    .audit_events
                    .push(EndpointAuditEvent::ownership_mismatch(
                        EndpointAuditAction::Create,
                        owner_id.clone(),
                        existing_owner_id,
                        canonical_name.clone(),
                    ));
            }
            return Err(ControlApiError::EndpointNameConflict(canonical_name));
        }
    };

    let (status_code, tunnel) = if let Some(requested_id) = requested_tunnel_id {
        if let Some(existing_tunnel) = store.tunnels.get_mut(&requested_id) {
            existing_tunnel.name = endpoint_name.clone();
            existing_tunnel.protocol = payload.protocol;
            existing_tunnel.destination_port = payload.destination_port;
            (StatusCode::OK, existing_tunnel.clone())
        } else {
            let tunnel = Tunnel {
                id: requested_id.clone(),
                owner_id,
                name: endpoint_name,
                protocol: payload.protocol,
                destination_port: payload.destination_port,
            };
            store.tunnels.insert(requested_id, tunnel.clone());
            (StatusCode::CREATED, tunnel)
        }
    } else {
        let tunnel_id = next_tunnel_id_ulid(&store);
        let tunnel = Tunnel {
            id: tunnel_id.clone(),
            owner_id,
            name: endpoint_name,
            protocol: payload.protocol,
            destination_port: payload.destination_port,
        };
        store.tunnels.insert(tunnel_id, tunnel.clone());
        (StatusCode::CREATED, tunnel)
    };

    let response_payload = CreateTunnelResponse {
        api_version: API_VERSION,
        tunnel,
    };
    let response_body =
        serde_json::to_string(&response_payload).map_err(|_| ControlApiError::StateUnavailable)?;
    let response = ControlPlaneResponse::new(status_code.as_u16(), response_body)
        .map_err(map_idempotency_error)?;
    store
        .idempotency
        .store_executed(
            request_id,
            idempotency_key,
            &normalized_payload,
            now,
            response,
        )
        .map_err(map_idempotency_error)?;

    Ok((status_code, Json(response_payload)).into_response())
}

async fn list_tunnels(
    State(state): State<ControlApiState>,
    headers: HeaderMap,
) -> Result<Json<ListTunnelsResponse>, ControlApiError> {
    let owner_id = authenticate_owner(&state, &headers)?;
    let store = state
        .store
        .lock()
        .map_err(|_| ControlApiError::StateUnavailable)?;

    let tunnels = store
        .tunnels
        .values()
        .filter(|tunnel| tunnel.owner_id == owner_id)
        .cloned()
        .collect();

    Ok(Json(ListTunnelsResponse {
        api_version: API_VERSION,
        tunnels,
    }))
}

async fn delete_tunnel(
    State(state): State<ControlApiState>,
    headers: HeaderMap,
    Path(tunnel_id): Path<String>,
) -> Result<Response, ControlApiError> {
    let idempotency_key = idempotency_key(&headers)?;
    let owner_id = authenticate_owner(&state, &headers)?;
    let normalized_payload = normalize_delete_tunnel_payload(&owner_id, &tunnel_id);
    let now = SystemTime::now();

    let mut store = state
        .store
        .lock()
        .map_err(|_| ControlApiError::StateUnavailable)?;
    let request_id = next_request_id(&mut store)?;

    if let Some(replayed) = store
        .idempotency
        .replay_or_conflict(request_id, idempotency_key, &normalized_payload, now)
        .map_err(map_idempotency_error)?
    {
        return render_idempotent_response(&replayed.response());
    }

    let existing_owner_and_name = store
        .tunnels
        .get(&tunnel_id)
        .map(|tunnel| (tunnel.owner_id.clone(), tunnel.name.clone()));

    match existing_owner_and_name {
        Some((existing_owner_id, endpoint_name)) if existing_owner_id != owner_id => {
            store
                .audit_events
                .push(EndpointAuditEvent::ownership_mismatch(
                    EndpointAuditAction::Delete,
                    owner_id,
                    existing_owner_id,
                    endpoint_name,
                ));
            Err(ControlApiError::OwnerMismatch)
        }
        Some(_) => {
            store.tunnels.remove(&tunnel_id);
            let response = ControlPlaneResponse::new(StatusCode::NO_CONTENT.as_u16(), "")
                .map_err(map_idempotency_error)?;
            store
                .idempotency
                .store_executed(
                    request_id,
                    idempotency_key,
                    &normalized_payload,
                    now,
                    response,
                )
                .map_err(map_idempotency_error)?;
            Ok(StatusCode::NO_CONTENT.into_response())
        }
        None => Err(ControlApiError::TunnelNotFound),
    }
}

async fn validate_token(
    State(state): State<ControlApiState>,
    headers: HeaderMap,
) -> Result<Json<ValidateTokenResponse>, ControlApiError> {
    let owner_id = authenticate_owner(&state, &headers)?;
    Ok(Json(ValidateTokenResponse {
        api_version: API_VERSION,
        valid: true,
        owner_id,
    }))
}

async fn proxy_tunnel_subdomain_request(
    State(state): State<ControlApiState>,
    OriginalUri(original_uri): OriginalUri,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let Some(tunnel_id) = tunnel_id_from_host_header(&headers, &state.tunnel_base_domain) else {
        return StatusCode::NOT_FOUND.into_response();
    };

    let proxied_path = original_uri.path().to_string();
    match proxy_tunnel_request(
        &state,
        tunnel_id,
        proxied_path,
        original_uri,
        method,
        headers,
        body,
    )
    .await
    {
        Ok(response) => response,
        Err(error) => error.into_response(),
    }
}

async fn proxy_tunnel_root_request(
    State(state): State<ControlApiState>,
    Path(tunnel_id): Path<String>,
    OriginalUri(original_uri): OriginalUri,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, ControlApiError> {
    proxy_tunnel_request(
        &state,
        tunnel_id,
        String::from("/"),
        original_uri,
        method,
        headers,
        body,
    )
    .await
}

async fn proxy_tunnel_path_request(
    State(state): State<ControlApiState>,
    Path((tunnel_id, proxied_path)): Path<(String, String)>,
    OriginalUri(original_uri): OriginalUri,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, ControlApiError> {
    proxy_tunnel_request(
        &state,
        tunnel_id,
        format!("/{}", proxied_path),
        original_uri,
        method,
        headers,
        body,
    )
    .await
}

async fn proxy_tunnel_request(
    state: &ControlApiState,
    tunnel_id: String,
    proxied_path: String,
    original_uri: axum::http::Uri,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, ControlApiError> {
    let tunnel = {
        let store = state
            .store
            .lock()
            .map_err(|_| ControlApiError::StateUnavailable)?;
        store
            .tunnels
            .get(&tunnel_id)
            .cloned()
            .ok_or(ControlApiError::TunnelNotFound)?
    };

    if tunnel.protocol != TunnelProtocol::Http {
        return Err(ControlApiError::TunnelProtocolUnsupported);
    }

    let path = if proxied_path.is_empty() {
        "/".to_string()
    } else if proxied_path.starts_with('/') {
        proxied_path
    } else {
        format!("/{proxied_path}")
    };
    let query_suffix = original_uri
        .query()
        .map(|query| format!("?{query}"))
        .unwrap_or_default();
    let target_url = format!(
        "http://{}:{}{}{}",
        state.tunnel_forward_host, tunnel.destination_port, path, query_suffix
    );

    let client = reqwest::Client::new();
    let mut upstream_request = client.request(method, &target_url).body(body);
    for (name, value) in &headers {
        if name == header::HOST || is_hop_by_hop_header(name.as_str()) {
            continue;
        }
        upstream_request = upstream_request.header(name, value);
    }

    let upstream_response = upstream_request
        .send()
        .await
        .map_err(|_| ControlApiError::TunnelForwardFailed)?;
    let status = StatusCode::from_u16(upstream_response.status().as_u16())
        .map_err(|_| ControlApiError::TunnelForwardFailed)?;

    let mut response_builder = Response::builder().status(status);
    for (name, value) in upstream_response.headers() {
        if is_hop_by_hop_header(name.as_str()) {
            continue;
        }
        response_builder = response_builder.header(name.as_str(), value.as_bytes());
    }

    let response_body = upstream_response
        .bytes()
        .await
        .map_err(|_| ControlApiError::TunnelForwardFailed)?;
    response_builder
        .body(axum::body::Body::from(response_body))
        .map_err(|_| ControlApiError::TunnelForwardFailed)
}

fn is_hop_by_hop_header(name: &str) -> bool {
    name.eq_ignore_ascii_case("connection")
        || name.eq_ignore_ascii_case("keep-alive")
        || name.eq_ignore_ascii_case("proxy-authenticate")
        || name.eq_ignore_ascii_case("proxy-authorization")
        || name.eq_ignore_ascii_case("te")
        || name.eq_ignore_ascii_case("trailer")
        || name.eq_ignore_ascii_case("transfer-encoding")
        || name.eq_ignore_ascii_case("upgrade")
}

fn authenticate_owner(
    state: &ControlApiState,
    headers: &HeaderMap,
) -> Result<String, ControlApiError> {
    let token = bearer_token(headers)?;
    let token_hash = hash_token(token);

    let store = state
        .store
        .lock()
        .map_err(|_| ControlApiError::StateUnavailable)?;

    let mut matched_owner: Option<String> = None;
    let mut matched_revoked = false;
    let mut matched_expired = false;
    for record in &store.tokens {
        let is_match = record.token_hash.ct_eq(&token_hash).unwrap_u8() == 1;
        if is_match {
            match record.state {
                SeedTokenState::Active => matched_owner = Some(record.owner_id.clone()),
                SeedTokenState::Revoked => matched_revoked = true,
                SeedTokenState::Expired => matched_expired = true,
            }
        }
    }

    if matched_revoked {
        return Err(ControlApiError::TokenRevoked);
    }
    if matched_expired {
        return Err(ControlApiError::TokenExpired);
    }

    matched_owner.ok_or(ControlApiError::TokenInvalid)
}

fn bearer_token(headers: &HeaderMap) -> Result<&str, ControlApiError> {
    let raw = headers
        .get(header::AUTHORIZATION)
        .ok_or(ControlApiError::TokenMissing)?
        .to_str()
        .map_err(|_| ControlApiError::TokenInvalid)?;

    raw.strip_prefix("Bearer ")
        .filter(|token| !token.trim().is_empty())
        .ok_or(ControlApiError::TokenInvalid)
}

fn idempotency_key(headers: &HeaderMap) -> Result<&str, ControlApiError> {
    let raw = headers
        .get(IDEMPOTENCY_KEY_HEADER)
        .ok_or(ControlApiError::IdempotencyKeyMissing)?
        .to_str()
        .map_err(|_| ControlApiError::IdempotencyKeyInvalid)?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ControlApiError::IdempotencyKeyInvalid);
    }
    Ok(trimmed)
}

fn next_request_id(store: &mut ControlStore) -> Result<RequestId, ControlApiError> {
    let raw = store.next_request_id;
    store.next_request_id = store
        .next_request_id
        .checked_add(1)
        .ok_or(ControlApiError::StateUnavailable)?;
    RequestId::try_from(raw).map_err(|_| ControlApiError::StateUnavailable)
}

fn next_tunnel_id_ulid(store: &ControlStore) -> String {
    loop {
        let candidate = Ulid::new().to_string().to_ascii_lowercase();
        if !store.tunnels.contains_key(&candidate) {
            return candidate;
        }
    }
}

fn normalize_tunnel_base_domain(value: String) -> String {
    let normalized = value
        .trim()
        .trim_matches('.')
        .to_ascii_lowercase()
        .to_string();
    if normalized.is_empty() {
        DEFAULT_TUNNEL_BASE_DOMAIN.to_string()
    } else {
        normalized
    }
}

fn tunnel_id_from_host_header(headers: &HeaderMap, tunnel_base_domain: &str) -> Option<String> {
    let host = headers.get(header::HOST)?.to_str().ok()?;
    let host = normalize_host(host)?;
    if host == tunnel_base_domain {
        return None;
    }

    let suffix = format!(".{tunnel_base_domain}");
    if !host.ends_with(&suffix) {
        return None;
    }

    let subdomain = &host[..host.len() - suffix.len()];
    if subdomain.is_empty() || subdomain.contains('.') {
        return None;
    }

    Some(subdomain.to_string())
}

fn normalize_host(raw_host: &str) -> Option<String> {
    let trimmed = raw_host.trim();
    if trimmed.is_empty() {
        return None;
    }

    let host_without_port = match trimmed.rsplit_once(':') {
        Some((host, port)) if port.chars().all(|ch| ch.is_ascii_digit()) && !host.contains(']') => {
            host
        }
        _ => trimmed,
    };

    let normalized = host_without_port
        .trim_matches('.')
        .to_ascii_lowercase()
        .to_string();
    if normalized.is_empty() {
        return None;
    }
    if normalized.starts_with('[') || normalized.contains('[') || normalized.contains(']') {
        return None;
    }
    Some(normalized)
}

fn normalize_create_tunnel_payload(owner_id: &str, payload: &CreateTunnelRequest) -> String {
    let tunnel_id = payload
        .tunnel_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_ascii_lowercase)
        .unwrap_or_else(|| "-".to_string());
    format!(
        "route:/v1/tunnels;verb:create;owner:{owner_id};tunnel_id:{tunnel_id};name:{};protocol:{};destination_port:{}",
        payload.name.trim().to_ascii_lowercase(),
        match payload.protocol {
            TunnelProtocol::Http => "http",
            TunnelProtocol::Tcp => "tcp",
        },
        payload.destination_port
    )
}

fn normalize_requested_tunnel_id(value: Option<&str>) -> Result<Option<String>, ControlApiError> {
    let Some(value) = value else {
        return Ok(None);
    };

    let normalized = value.trim().to_ascii_lowercase();
    if normalized.is_empty() {
        return Err(ControlApiError::InvalidRequest("tunnel_id"));
    }

    let upper = normalized.to_ascii_uppercase();
    Ulid::from_string(&upper).map_err(|_| ControlApiError::InvalidRequest("tunnel_id"))?;
    Ok(Some(normalized))
}

fn normalize_delete_tunnel_payload(owner_id: &str, tunnel_id: &str) -> String {
    format!(
        "route:/v1/tunnels/:tunnel_id;verb:delete;owner:{owner_id};tunnel_id:{}",
        tunnel_id.trim().to_ascii_lowercase()
    )
}

fn render_idempotent_response(
    response: &ControlPlaneResponse,
) -> Result<Response, ControlApiError> {
    let status = StatusCode::from_u16(response.status_code)
        .map_err(|_| ControlApiError::StateUnavailable)?;

    if response.body.is_empty() {
        return Ok(status.into_response());
    }

    Ok((
        status,
        [(header::CONTENT_TYPE, "application/json")],
        response.body.clone(),
    )
        .into_response())
}

fn map_idempotency_error(err: ControlPlaneIdempotencyError) -> ControlApiError {
    match err {
        ControlPlaneIdempotencyError::InvalidDedupWindow
        | ControlPlaneIdempotencyError::InvalidStatusCode { .. }
        | ControlPlaneIdempotencyError::ClockOverflow => ControlApiError::StateUnavailable,
        ControlPlaneIdempotencyError::InvalidIdempotencyKey => {
            ControlApiError::IdempotencyKeyInvalid
        }
        ControlPlaneIdempotencyError::InvalidNormalizedPayload => {
            ControlApiError::InvalidRequest("idempotency_payload")
        }
        ControlPlaneIdempotencyError::PayloadMismatchConflict { .. } => {
            ControlApiError::IdempotencyPayloadConflict
        }
    }
}

fn hash_token(token: &str) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(token.as_bytes());
    hasher.finalize().into()
}

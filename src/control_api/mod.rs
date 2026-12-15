use crate::domain::control_plane_idempotency::{
    ControlPlaneIdempotencyError, ControlPlaneIdempotencyStore, ControlPlaneResponse,
};
use crate::domain::id::RequestId;
use crate::endpoint_policy::{
    self, EndpointAuditAction, EndpointAuditEvent, EndpointPolicyError, ExistingEndpoint,
};
use crate::http_proxy::HttpForwarder;
use crate::metrics::{record_ui_action_metric, record_ui_request_metric};
use crate::runtime::observability::{emit_structured_log_event, StructuredLogContext};
use crate::ssh_share::{random_token, SshShareError, SshShareRegistry};
use axum::extract::ws::{Message as WsMessage, WebSocket, WebSocketUpgrade};
use axum::extract::OriginalUri;
use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, HeaderValue, Method, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::{
    body::{Body, Bytes},
    Json, Router,
};
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use futures_util::{SinkExt, StreamExt};
use miette::Diagnostic;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use subtle::ConstantTimeEq;
use thiserror::Error;
use tower_http::compression::CompressionLayer;
use ulid::Ulid;

mod ui;

pub const API_VERSION: &str = "v1";
const IDEMPOTENCY_KEY_HEADER: &str = "Idempotency-Key";
const DEFAULT_TUNNEL_FORWARD_HOST: &str = "127.0.0.1";
const DEFAULT_TUNNEL_BASE_DOMAIN: &str = "grip.local";
const UI_SESSION_COOKIE_NAME: &str = "grip_ui_session";
const SSH_PARTICIPANT_COOKIE_NAME: &str = "grip_ssh_participant";
const UI_SESSION_CSRF_HEADER: &str = "X-Grip-Csrf-Token";
const UI_SESSION_MAX_AGE_SECONDS: u64 = 43_200;
const UI_API_CORS_ALLOW_METHODS: &str = "GET,POST,DELETE,OPTIONS";
const UI_API_CORS_ALLOW_HEADERS: &str =
    "authorization,content-type,idempotency-key,x-grip-csrf-token";
const UI_API_CORS_ALLOW_CREDENTIALS: &str = "true";
const OWNER_MUTATION_RATE_LIMIT_WINDOW_SECONDS: u64 = 60;
const OWNER_CREATE_RATE_LIMIT_MAX: usize = 30;
const OWNER_DELETE_RATE_LIMIT_MAX: usize = 60;

#[derive(Clone)]
pub struct ControlApiState {
    store: Arc<Mutex<ControlStore>>,
    tunnel_forward_host: String,
    tunnel_base_domain: String,
    http_forwarder: HttpForwarder,
    ssh_shares: SshShareRegistry,
    ui_cors_allowed_origins: Vec<String>,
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
                ui_sessions: HashMap::new(),
                owner_mutation_attempts: HashMap::new(),
                audit_events: Vec::new(),
                idempotency: ControlPlaneIdempotencyStore::default(),
            })),
            tunnel_forward_host: tunnel_forward_host.into(),
            tunnel_base_domain: normalize_tunnel_base_domain(tunnel_base_domain.into()),
            http_forwarder: HttpForwarder::new(),
            ssh_shares: SshShareRegistry::new(),
            ui_cors_allowed_origins: Vec::new(),
        }
    }

    pub fn audit_events(&self) -> Result<Vec<EndpointAuditEvent>, ControlApiError> {
        let store = self
            .store
            .lock()
            .map_err(|_| ControlApiError::StateUnavailable)?;
        Ok(store.audit_events.clone())
    }

    pub fn with_ui_cors_allowed_origins<I, S>(mut self, origins: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.ui_cors_allowed_origins = origins
            .into_iter()
            .map(Into::into)
            .filter_map(normalize_origin)
            .collect();
        self
    }
}

pub fn router(state: ControlApiState) -> Router {
    let ui_api = ui_api_router(state.clone());
    Router::new()
        .nest("/ui/api", ui_api)
        .route("/", axum::routing::any(ui_home_or_tunnel_root))
        .route("/ui", axum::routing::get(ui::ui_index))
        .route("/ui/", axum::routing::get(ui::ui_index))
        .route("/ui/*path", axum::routing::get(ui::ui_asset_or_index))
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
        .route(
            "/v1/ssh-shares",
            axum::routing::post(create_ssh_share).get(list_ssh_shares),
        )
        .route(
            "/v1/ssh-shares/:share_id/join",
            axum::routing::post(join_ssh_share).get(ssh_share_join_status),
        )
        .route(
            "/v1/ssh-shares/:share_id/invites",
            axum::routing::post(mint_ssh_share_invite),
        )
        .route(
            "/v1/ssh-shares/:share_id",
            axum::routing::get(ssh_share_public_info).delete(delete_ssh_share),
        )
        .route(
            "/v1/ssh-shares/:share_id/approve/:participant_id",
            axum::routing::post(approve_ssh_participant),
        )
        .route(
            "/v1/ssh-shares/:share_id/participants/:participant_id",
            axum::routing::delete(revoke_ssh_participant),
        )
        .route(
            "/v1/ssh-shares/:share_id/agent",
            axum::routing::get(ssh_share_agent_websocket),
        )
        .route(
            "/v1/ssh-shares/:share_id/connect",
            axum::routing::get(ssh_share_participant_websocket),
        )
        .fallback(axum::routing::any(proxy_tunnel_subdomain_request))
        .layer(CompressionLayer::new())
        .with_state(state)
}

async fn ui_home_or_tunnel_root(
    State(state): State<ControlApiState>,
    OriginalUri(original_uri): OriginalUri,
    method: Method,
    headers: HeaderMap,
    body: Body,
) -> Response {
    if let Some(tunnel_id) = tunnel_id_from_host_header(&headers, &state.tunnel_base_domain) {
        if state.ssh_shares.get(&tunnel_id).is_ok() {
            return ui::ssh_share_index(&tunnel_id);
        }
        return match proxy_tunnel_request(
            &state,
            tunnel_id,
            String::from("/"),
            original_uri,
            method,
            headers,
            body,
        )
        .await
        {
            Ok(response) => response,
            Err(error) => error.into_response(),
        };
    }

    if method == Method::GET || method == Method::HEAD {
        return ui::ui_index().await;
    }

    StatusCode::NOT_FOUND.into_response()
}

pub fn ui_adapter_ready() -> bool {
    ui::ui_adapter_ready()
}

fn ui_api_router(state: ControlApiState) -> Router<ControlApiState> {
    Router::new()
        .route(
            "/session/login",
            axum::routing::post(ui_session_login).options(ui_api_preflight),
        )
        .route(
            "/session/logout",
            axum::routing::post(ui_session_logout).options(ui_api_preflight),
        )
        .route(
            "/session/whoami",
            axum::routing::get(ui_session_whoami).options(ui_api_preflight),
        )
        .route(
            "/tokens/validate",
            axum::routing::get(ui_validate_token).options(ui_api_preflight),
        )
        .route(
            "/tunnels",
            axum::routing::post(ui_create_tunnel)
                .get(ui_list_tunnels)
                .options(ui_api_preflight),
        )
        .route(
            "/tunnels/:tunnel_id",
            axum::routing::delete(ui_delete_tunnel).options(ui_api_preflight),
        )
        .layer(middleware::from_fn_with_state(
            state,
            ui_api_cors_middleware,
        ))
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
    ui_sessions: HashMap<String, UiSession>,
    owner_mutation_attempts: HashMap<String, Vec<SystemTime>>,
    audit_events: Vec<EndpointAuditEvent>,
    idempotency: ControlPlaneIdempotencyStore,
}

#[derive(Debug)]
struct TokenRecord {
    owner_id: String,
    token_hash: [u8; 32],
    state: SeedTokenState,
}

#[derive(Debug, Clone)]
struct UiSession {
    owner_id: String,
    csrf_token: String,
    expires_at: SystemTime,
}

#[derive(Debug, Clone, Copy)]
enum OwnerMutationAction {
    CreateTunnel,
    CreateSshShare,
    CreateSshInvite,
    DeleteTunnel,
}

impl OwnerMutationAction {
    fn as_str(self) -> &'static str {
        match self {
            Self::CreateTunnel => "create_tunnel",
            Self::CreateSshShare => "create_ssh_share",
            Self::CreateSshInvite => "create_ssh_invite",
            Self::DeleteTunnel => "delete_tunnel",
        }
    }

    fn limit(self) -> usize {
        match self {
            Self::CreateTunnel => OWNER_CREATE_RATE_LIMIT_MAX,
            Self::CreateSshShare => OWNER_CREATE_RATE_LIMIT_MAX,
            Self::CreateSshInvite => OWNER_CREATE_RATE_LIMIT_MAX,
            Self::DeleteTunnel => OWNER_DELETE_RATE_LIMIT_MAX,
        }
    }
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

#[derive(Debug, Clone, Serialize)]
pub struct UiSessionResponse {
    pub api_version: &'static str,
    pub owner_id: String,
    pub csrf_token: String,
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
    #[error("ui session cookie is missing")]
    #[diagnostic(
        code(grip::control_api::session_missing),
        help("Login at `/ui/api/session/login` and retry with returned cookie.")
    )]
    SessionMissing,
    #[error("ui session is invalid")]
    #[diagnostic(
        code(grip::control_api::session_invalid),
        help("Login again to create a fresh UI session.")
    )]
    SessionInvalid,
    #[error("ui session has expired")]
    #[diagnostic(
        code(grip::control_api::session_expired),
        help("Login again to refresh the UI session.")
    )]
    SessionExpired,
    #[error("csrf token is missing for cookie-authenticated mutating request")]
    #[diagnostic(
        code(grip::control_api::csrf_token_missing),
        help("Provide `X-Grip-Csrf-Token` from session login response.")
    )]
    CsrfTokenMissing,
    #[error("csrf token is invalid")]
    #[diagnostic(
        code(grip::control_api::csrf_token_invalid),
        help("Re-fetch session (`/ui/api/session/whoami`) and retry with current CSRF token.")
    )]
    CsrfTokenInvalid,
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
    #[error("owner mutation rate limit exceeded")]
    #[diagnostic(
        code(grip::control_api::rate_limited),
        help("Reduce create/delete request rate or retry after a short backoff window.")
    )]
    RateLimited,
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
    #[error("SSH share was not found")]
    #[diagnostic(
        code(grip::control_api::ssh_share_not_found),
        help("Check the share URL or create a new SSH share.")
    )]
    SshShareNotFound,
    #[error("SSH share has expired")]
    #[diagnostic(
        code(grip::control_api::ssh_share_expired),
        help("Ask the owner to create a new share.")
    )]
    SshShareExpired,
    #[error("SSH share credential is invalid or has already been used")]
    #[diagnostic(
        code(grip::control_api::ssh_share_credential_invalid),
        help("Use a fresh share link from the owner.")
    )]
    SshShareCredentialInvalid,
    #[error("SSH share agent is already connected")]
    #[diagnostic(
        code(grip::control_api::ssh_share_agent_conflict),
        help("Stop the existing local `grip ssh` session before reconnecting the agent.")
    )]
    SshShareAgentAlreadyConnected,
    #[error("SSH share agent is disconnected")]
    #[diagnostic(
        code(grip::control_api::ssh_share_agent_disconnected),
        help("Wait for the local agent to reconnect or ask the owner to restart the share.")
    )]
    SshShareAgentDisconnected,
}

impl ControlApiError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::TokenMissing => "CONTROL_TOKEN_MISSING",
            Self::TokenInvalid => "CONTROL_TOKEN_INVALID",
            Self::TokenRevoked => "CONTROL_TOKEN_REVOKED",
            Self::TokenExpired => "CONTROL_TOKEN_EXPIRED",
            Self::SessionMissing => "CONTROL_SESSION_MISSING",
            Self::SessionInvalid => "CONTROL_SESSION_INVALID",
            Self::SessionExpired => "CONTROL_SESSION_EXPIRED",
            Self::CsrfTokenMissing => "CONTROL_CSRF_TOKEN_MISSING",
            Self::CsrfTokenInvalid => "CONTROL_CSRF_TOKEN_INVALID",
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
            Self::RateLimited => "CONTROL_RATE_LIMITED",
            Self::TunnelProtocolUnsupported => "CONTROL_TUNNEL_PROTOCOL_UNSUPPORTED",
            Self::TunnelForwardFailed => "CONTROL_TUNNEL_FORWARD_FAILED",
            Self::SshShareNotFound => "CONTROL_SSH_SHARE_NOT_FOUND",
            Self::SshShareExpired => "CONTROL_SSH_SHARE_EXPIRED",
            Self::SshShareCredentialInvalid => "CONTROL_SSH_SHARE_CREDENTIAL_INVALID",
            Self::SshShareAgentAlreadyConnected => "CONTROL_SSH_SHARE_AGENT_CONFLICT",
            Self::SshShareAgentDisconnected => "CONTROL_SSH_SHARE_AGENT_DISCONNECTED",
        }
    }

    pub fn help(&self) -> &'static str {
        match self {
            Self::TokenMissing => "Provide `Authorization: Bearer <token>` in the request.",
            Self::TokenInvalid => "Re-run login and retry with a valid token.",
            Self::TokenRevoked => "Re-authenticate with a non-revoked token.",
            Self::TokenExpired => "Refresh the token and retry.",
            Self::SessionMissing => {
                "Login at `/ui/api/session/login` and retry with returned cookie."
            }
            Self::SessionInvalid => "Login again to create a fresh UI session.",
            Self::SessionExpired => "Login again to refresh the UI session.",
            Self::CsrfTokenMissing => {
                "Provide `X-Grip-Csrf-Token` from session login response."
            }
            Self::CsrfTokenInvalid => {
                "Re-fetch session (`/ui/api/session/whoami`) and retry with current CSRF token."
            }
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
            Self::RateLimited => {
                "Reduce create/delete request rate or retry after a short backoff window."
            }
            Self::TunnelProtocolUnsupported => {
                "Use an HTTP tunnel and route traffic through `<tunnel-id>.grip.local`."
            }
            Self::TunnelForwardFailed => {
                "Ensure the local destination service is reachable and retry."
            }
            Self::SshShareNotFound => "Check the share ID and retry.",
            Self::SshShareExpired => "Ask the owner for a new share URL.",
            Self::SshShareCredentialInvalid => "Use a fresh, owner-issued share URL.",
            Self::SshShareAgentAlreadyConnected => "Stop the existing local agent before reconnecting.",
            Self::SshShareAgentDisconnected => "Wait for the local SSH agent to reconnect.",
        }
    }

    pub fn status_code(&self) -> StatusCode {
        match self {
            Self::TokenMissing
            | Self::TokenInvalid
            | Self::TokenRevoked
            | Self::TokenExpired
            | Self::SessionMissing
            | Self::SessionInvalid
            | Self::SessionExpired => StatusCode::UNAUTHORIZED,
            Self::CsrfTokenMissing | Self::CsrfTokenInvalid => StatusCode::FORBIDDEN,
            Self::InvalidRequest(_) => StatusCode::BAD_REQUEST,
            Self::EndpointNameInvalid => StatusCode::BAD_REQUEST,
            Self::EndpointNameConflict(_) => StatusCode::CONFLICT,
            Self::TunnelIdConflict(_) => StatusCode::CONFLICT,
            Self::TunnelNotFound => StatusCode::NOT_FOUND,
            Self::OwnerMismatch => StatusCode::FORBIDDEN,
            Self::StateUnavailable => StatusCode::SERVICE_UNAVAILABLE,
            Self::IdempotencyKeyMissing | Self::IdempotencyKeyInvalid => StatusCode::BAD_REQUEST,
            Self::IdempotencyPayloadConflict => StatusCode::CONFLICT,
            Self::RateLimited => StatusCode::TOO_MANY_REQUESTS,
            Self::TunnelProtocolUnsupported => StatusCode::BAD_REQUEST,
            Self::TunnelForwardFailed => StatusCode::BAD_GATEWAY,
            Self::SshShareNotFound => StatusCode::NOT_FOUND,
            Self::SshShareExpired => StatusCode::GONE,
            Self::SshShareCredentialInvalid => StatusCode::UNAUTHORIZED,
            Self::SshShareAgentAlreadyConnected => StatusCode::CONFLICT,
            Self::SshShareAgentDisconnected => StatusCode::BAD_GATEWAY,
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

#[derive(Debug, Deserialize)]
struct CreateSshShareRequest {
    #[serde(default)]
    ttl_secs: Option<u64>,
    #[serde(default)]
    require_approval: bool,
    #[serde(default)]
    read_only: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CreateSshShareResponse {
    api_version: &'static str,
    share_id: String,
    tunnel_base_domain: String,
    agent_token: String,
    join_token: String,
    expires_at_unix: u64,
}

#[derive(Debug, Serialize)]
struct MintSshShareInviteResponse {
    api_version: &'static str,
    join_token: String,
    expires_at_unix: u64,
}

#[derive(Debug, Deserialize)]
struct JoinSshShareRequest {
    join_token: String,
}

#[derive(Debug, Serialize)]
struct JoinSshShareResponse {
    api_version: &'static str,
    participant_id: String,
    state: &'static str,
    read_only: bool,
    expires_at_unix: u64,
}

#[derive(Debug, Serialize)]
struct SshShareJoinStatusResponse {
    api_version: &'static str,
    participant_id: String,
    state: &'static str,
    read_only: bool,
    expires_at_unix: u64,
}

#[derive(Debug, Serialize)]
struct SshSharePublicInfo {
    api_version: &'static str,
    expires_at_unix: u64,
    read_only: bool,
    require_approval: bool,
}

#[derive(Debug, Serialize)]
struct ListSshSharesResponse {
    api_version: &'static str,
    shares: Vec<SshShareSummary>,
}

#[derive(Debug, Serialize)]
struct SshShareSummary {
    share_id: String,
    expires_at_unix: u64,
    agent_connected: bool,
    read_only: bool,
    require_approval: bool,
    participants: Vec<SshParticipantSummary>,
}

#[derive(Debug, Serialize)]
struct SshParticipantSummary {
    participant_id: String,
    connected: bool,
    approved: bool,
    read_only: bool,
}

async fn list_ssh_shares(
    State(state): State<ControlApiState>,
    headers: HeaderMap,
) -> Result<Json<ListSshSharesResponse>, ControlApiError> {
    let owner_id = authenticate_owner(&state, &headers)?;
    let shares = state
        .ssh_shares
        .list_owner(&owner_id)
        .map_err(map_ssh_share_error)?;
    let mut summaries = Vec::with_capacity(shares.len());
    for share in shares {
        let expires_at_unix = share
            .expires_at
            .duration_since(UNIX_EPOCH)
            .map_err(|_| ControlApiError::StateUnavailable)?
            .as_secs();
        let participants = share
            .participants_snapshot()
            .map_err(map_ssh_share_error)?
            .into_iter()
            .map(|participant| SshParticipantSummary {
                participant_id: participant.id,
                connected: participant.connected,
                approved: participant.approved,
                read_only: participant.read_only,
            })
            .collect();
        summaries.push(SshShareSummary {
            share_id: share.id.clone(),
            expires_at_unix,
            agent_connected: share.agent_connected().await,
            read_only: share.read_only,
            require_approval: share.require_approval,
            participants,
        });
    }
    Ok(Json(ListSshSharesResponse {
        api_version: API_VERSION,
        shares: summaries,
    }))
}

async fn ssh_share_public_info(
    State(state): State<ControlApiState>,
    Path(share_id): Path<String>,
) -> Result<Json<SshSharePublicInfo>, ControlApiError> {
    let share = state
        .ssh_shares
        .get(&share_id)
        .map_err(map_ssh_share_error)?;
    Ok(Json(SshSharePublicInfo {
        api_version: API_VERSION,
        expires_at_unix: share
            .expires_at
            .duration_since(UNIX_EPOCH)
            .map_err(|_| ControlApiError::StateUnavailable)?
            .as_secs(),
        read_only: share.read_only,
        require_approval: share.require_approval,
    }))
}

async fn create_ssh_share(
    State(state): State<ControlApiState>,
    headers: HeaderMap,
    Json(payload): Json<CreateSshShareRequest>,
) -> Result<Response, ControlApiError> {
    let owner_id = authenticate_owner(&state, &headers)?;
    let idempotency_key = idempotency_key(&headers)?;
    let ttl_secs = payload
        .ttl_secs
        .unwrap_or(crate::ssh_share::DEFAULT_SHARE_TTL_SECS);
    if !(60..=crate::ssh_share::MAX_SHARE_TTL_SECS).contains(&ttl_secs) {
        return Err(ControlApiError::InvalidRequest("ttl_secs"));
    }
    let normalized_payload = format!(
        "route:/v1/ssh-shares;verb:post;owner:{owner_id};ttl_secs:{ttl_secs};approve:{};read_only:{}",
        payload.require_approval, payload.read_only
    );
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

    enforce_owner_mutation_rate_limit(
        &mut store,
        &owner_id,
        OwnerMutationAction::CreateSshShare,
        now,
    )?;
    let created = state
        .ssh_shares
        .create(
            owner_id,
            Duration::from_secs(ttl_secs),
            payload.require_approval,
            payload.read_only,
        )
        .map_err(map_ssh_share_error)?;
    let expires_at_unix = created
        .expires_at
        .duration_since(UNIX_EPOCH)
        .map_err(|_| ControlApiError::StateUnavailable)?
        .as_secs();
    let response_payload = CreateSshShareResponse {
        api_version: API_VERSION,
        share_id: created.id,
        tunnel_base_domain: state.tunnel_base_domain.clone(),
        agent_token: created.agent_token,
        join_token: created.join_token,
        expires_at_unix,
    };
    let response_body =
        serde_json::to_string(&response_payload).map_err(|_| ControlApiError::StateUnavailable)?;
    let response = ControlPlaneResponse::new(StatusCode::CREATED.as_u16(), response_body)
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

    Ok((StatusCode::CREATED, Json(response_payload)).into_response())
}

async fn mint_ssh_share_invite(
    State(state): State<ControlApiState>,
    Path(share_id): Path<String>,
    headers: HeaderMap,
) -> Result<Json<MintSshShareInviteResponse>, ControlApiError> {
    let owner_id = authenticate_owner(&state, &headers)?;
    let now = SystemTime::now();
    {
        let mut store = state
            .store
            .lock()
            .map_err(|_| ControlApiError::StateUnavailable)?;
        enforce_owner_mutation_rate_limit(
            &mut store,
            &owner_id,
            OwnerMutationAction::CreateSshInvite,
            now,
        )?;
    }
    let share = state
        .ssh_shares
        .get(&share_id)
        .map_err(map_ssh_share_error)?;
    let join_token = share
        .mint_join_token(&owner_id)
        .map_err(map_ssh_share_error)?;
    let expires_at_unix = share
        .expires_at
        .duration_since(UNIX_EPOCH)
        .map_err(|_| ControlApiError::StateUnavailable)?
        .as_secs();
    Ok(Json(MintSshShareInviteResponse {
        api_version: API_VERSION,
        join_token,
        expires_at_unix,
    }))
}

async fn join_ssh_share(
    State(state): State<ControlApiState>,
    Path(share_id): Path<String>,
    headers: HeaderMap,
    Json(payload): Json<JoinSshShareRequest>,
) -> Result<Response, ControlApiError> {
    if !same_origin_request(&headers) {
        return Err(ControlApiError::SshShareCredentialInvalid);
    }
    let share = state
        .ssh_shares
        .get(&share_id)
        .map_err(map_ssh_share_error)?;
    let cookie_token = random_token();
    let participant = share
        .consume_join_token(&payload.join_token, &cookie_token)
        .map_err(map_ssh_share_error)?;

    let state_text = if participant.approved {
        "connected"
    } else {
        "pending_approval"
    };
    if !participant.approved {
        let join_event = serde_json::json!({
            "type": "join_requested",
            "participant_id": participant.id,
        });
        let mut frame = vec![crate::ssh_share::FRAME_CONTROL];
        frame.extend_from_slice(join_event.to_string().as_bytes());
        share
            .send_to_agent(Bytes::from(frame))
            .await
            .map_err(map_ssh_share_error)?;
    } else {
        let event =
            serde_json::json!({"type":"participant_connected", "participant_id":participant.id});
        let mut frame = vec![crate::ssh_share::FRAME_CONTROL];
        frame.extend_from_slice(event.to_string().as_bytes());
        let _ = share.send_to_agent(Bytes::from(frame)).await;
    }

    let response = JoinSshShareResponse {
        api_version: API_VERSION,
        participant_id: participant.id,
        state: state_text,
        read_only: participant.read_only,
        expires_at_unix: share
            .expires_at
            .duration_since(UNIX_EPOCH)
            .map_err(|_| ControlApiError::StateUnavailable)?
            .as_secs(),
    };
    let cookie_max_age_secs = share
        .expires_at
        .duration_since(SystemTime::now())
        .unwrap_or_default()
        .as_secs()
        .max(1);
    let cookie = build_ssh_participant_cookie(
        &share_id,
        &cookie_token,
        should_set_secure_cookie(&headers),
        cookie_max_age_secs,
    );
    Ok((
        StatusCode::OK,
        [(header::SET_COOKIE, cookie)],
        Json(response),
    )
        .into_response())
}

async fn ssh_share_join_status(
    State(state): State<ControlApiState>,
    Path(share_id): Path<String>,
    headers: HeaderMap,
) -> Result<Json<SshShareJoinStatusResponse>, ControlApiError> {
    let share = state
        .ssh_shares
        .get(&share_id)
        .map_err(map_ssh_share_error)?;
    let cookie = ssh_participant_cookie_from_headers(&headers)
        .ok_or(ControlApiError::SshShareCredentialInvalid)?;
    let participant = share
        .participant_for_cookie(&cookie)
        .map_err(map_ssh_share_error)?;
    Ok(Json(SshShareJoinStatusResponse {
        api_version: API_VERSION,
        participant_id: participant.id,
        state: if participant.approved {
            "connected"
        } else {
            "pending_approval"
        },
        read_only: participant.read_only,
        expires_at_unix: share
            .expires_at
            .duration_since(UNIX_EPOCH)
            .map_err(|_| ControlApiError::StateUnavailable)?
            .as_secs(),
    }))
}

async fn approve_ssh_participant(
    State(state): State<ControlApiState>,
    Path((share_id, participant_id)): Path<(String, String)>,
    headers: HeaderMap,
) -> Result<StatusCode, ControlApiError> {
    let owner_id = authenticate_owner(&state, &headers)?;
    let share = state
        .ssh_shares
        .get(&share_id)
        .map_err(map_ssh_share_error)?;
    share
        .approve_participant(&owner_id, &participant_id)
        .map_err(map_ssh_share_error)?;
    let event =
        serde_json::json!({"type":"participant_connected", "participant_id":participant_id});
    let mut frame = vec![crate::ssh_share::FRAME_CONTROL];
    frame.extend_from_slice(event.to_string().as_bytes());
    let _ = share.send_to_agent(Bytes::from(frame)).await;
    Ok(StatusCode::NO_CONTENT)
}

async fn revoke_ssh_participant(
    State(state): State<ControlApiState>,
    Path((share_id, participant_id)): Path<(String, String)>,
    headers: HeaderMap,
) -> Result<Response, ControlApiError> {
    let owner_id = authenticate_owner(&state, &headers)?;
    let key = idempotency_key(&headers)?;
    let normalized = format!(
        "route:/v1/ssh-shares/:share_id/participants/:participant_id;verb:delete;owner:{owner_id};share_id:{share_id};participant_id:{participant_id}"
    );
    let now = SystemTime::now();
    let mut store = state
        .store
        .lock()
        .map_err(|_| ControlApiError::StateUnavailable)?;
    let request_id = next_request_id(&mut store)?;
    if let Some(replayed) = store
        .idempotency
        .replay_or_conflict(request_id, key, &normalized, now)
        .map_err(map_idempotency_error)?
    {
        return render_idempotent_response(&replayed.response());
    }
    let share = state
        .ssh_shares
        .get(&share_id)
        .map_err(map_ssh_share_error)?;
    share
        .revoke_participant(&owner_id, &participant_id)
        .map_err(map_ssh_share_error)?;
    store
        .idempotency
        .store_executed(
            request_id,
            key,
            &normalized,
            now,
            ControlPlaneResponse::new(StatusCode::NO_CONTENT.as_u16(), "")
                .map_err(map_idempotency_error)?,
        )
        .map_err(map_idempotency_error)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn delete_ssh_share(
    State(state): State<ControlApiState>,
    Path(share_id): Path<String>,
    headers: HeaderMap,
) -> Result<Response, ControlApiError> {
    let owner_id = authenticate_owner(&state, &headers)?;
    let key = idempotency_key(&headers)?;
    let normalized = format!(
        "route:/v1/ssh-shares/:share_id;verb:delete;owner:{owner_id};share_id:{}",
        share_id.trim().to_ascii_lowercase()
    );
    let now = SystemTime::now();
    let mut store = state
        .store
        .lock()
        .map_err(|_| ControlApiError::StateUnavailable)?;
    let request_id = next_request_id(&mut store)?;
    if let Some(replayed) = store
        .idempotency
        .replay_or_conflict(request_id, key, &normalized, now)
        .map_err(map_idempotency_error)?
    {
        return render_idempotent_response(&replayed.response());
    }
    enforce_owner_mutation_rate_limit(
        &mut store,
        &owner_id,
        OwnerMutationAction::DeleteTunnel,
        now,
    )?;
    state
        .ssh_shares
        .remove(&share_id, &owner_id)
        .map_err(map_ssh_share_error)?;
    store
        .idempotency
        .store_executed(
            request_id,
            key,
            &normalized,
            now,
            ControlPlaneResponse::new(StatusCode::NO_CONTENT.as_u16(), "")
                .map_err(map_idempotency_error)?,
        )
        .map_err(map_idempotency_error)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn ssh_share_agent_websocket(
    State(state): State<ControlApiState>,
    Path(share_id): Path<String>,
    headers: HeaderMap,
    websocket: WebSocketUpgrade,
) -> Result<Response, ControlApiError> {
    let token = bearer_token(&headers).map_err(|_| ControlApiError::SshShareCredentialInvalid)?;
    let share = state
        .ssh_shares
        .get(&share_id)
        .map_err(map_ssh_share_error)?;
    share
        .verify_agent_token(token)
        .map_err(map_ssh_share_error)?;
    let response = websocket
        .max_message_size(256 * 1024)
        .max_frame_size(256 * 1024)
        .on_upgrade(move |socket| ssh_share_agent_socket(socket, share));
    Ok(response)
}

async fn ssh_share_participant_websocket(
    State(state): State<ControlApiState>,
    Path(share_id): Path<String>,
    headers: HeaderMap,
    websocket: WebSocketUpgrade,
) -> Result<Response, ControlApiError> {
    if !same_origin_request(&headers) {
        return Err(ControlApiError::SshShareCredentialInvalid);
    }
    let share = state
        .ssh_shares
        .get(&share_id)
        .map_err(map_ssh_share_error)?;
    let cookie = ssh_participant_cookie_from_headers(&headers)
        .ok_or(ControlApiError::SshShareCredentialInvalid)?;
    let participant = share
        .participant_for_cookie(&cookie)
        .map_err(map_ssh_share_error)?;
    if !participant.approved {
        return Err(ControlApiError::SshShareCredentialInvalid);
    }
    let response = websocket
        .max_message_size(256 * 1024)
        .max_frame_size(256 * 1024)
        .on_upgrade(move |socket| ssh_share_participant_socket(socket, share, cookie));
    Ok(response)
}

async fn ssh_share_agent_socket(socket: WebSocket, share: Arc<crate::ssh_share::SshShare>) {
    let Ok(mut agent_input) = share.attach_agent().await else {
        return;
    };
    let (mut sender, mut receiver) = socket.split();
    let mut expiry_check = tokio::time::interval(Duration::from_secs(1));
    loop {
        tokio::select! {
            _ = expiry_check.tick() => {
                if share.ensure_live().is_err() {
                    let _ = sender.send(WsMessage::Close(Some(axum::extract::ws::CloseFrame {
                        code: axum::extract::ws::close_code::POLICY,
                        reason: "share_ended".into(),
                    }))).await;
                    break;
                }
            }
            incoming = receiver.next() => match incoming {
                Some(Ok(WsMessage::Binary(frame))) => {
                    if share.send_to_participants(Bytes::from(frame)).is_err() { break; }
                }
                Some(Ok(WsMessage::Ping(payload))) => {
                    if sender.send(WsMessage::Pong(payload)).await.is_err() { break; }
                }
                Some(Ok(WsMessage::Close(_))) | None | Some(Err(_)) => break,
                _ => {}
            },
            outgoing = agent_input.recv() => match outgoing {
                Some(frame) => {
                    if sender.send(WsMessage::Binary(frame.to_vec())).await.is_err() { break; }
                }
                None => break,
            }
        }
    }
    share.detach_agent().await;
}

async fn ssh_share_participant_socket(
    socket: WebSocket,
    share: Arc<crate::ssh_share::SshShare>,
    cookie: String,
) {
    let participant = match share.attach_participant(&cookie) {
        Ok(participant) if participant.approved => participant,
        _ => return,
    };
    let mut from_agent = share.subscribe_to_agent();
    let reconnect_event = serde_json::json!({
        "type": "participant_reconnected",
        "participant_id": participant.id,
    });
    let mut reconnect_frame = vec![crate::ssh_share::FRAME_CONTROL];
    reconnect_frame.extend_from_slice(reconnect_event.to_string().as_bytes());
    if share
        .send_to_agent(Bytes::from(reconnect_frame))
        .await
        .is_err()
    {
        share.detach_participant(&cookie);
        return;
    }
    let (mut sender, mut receiver) = socket.split();
    let mut expiry_check = tokio::time::interval(Duration::from_secs(1));
    loop {
        tokio::select! {
            _ = expiry_check.tick() => {
                if share.ensure_live().is_err()
                    || !share.participant_for_cookie(&cookie).map(|current| current.approved).unwrap_or(false)
                {
                    let _ = sender.send(WsMessage::Close(Some(axum::extract::ws::CloseFrame {
                        code: axum::extract::ws::close_code::POLICY,
                        reason: "share_ended".into(),
                    }))).await;
                    break;
                }
            }
            incoming = receiver.next() => match incoming {
                Some(Ok(WsMessage::Binary(frame))) => {
                    // Read-only viewers still need to grant output credit and exchange
                    // liveness pings; terminal input and resize remain driver-only.
                    let frame_type = frame.get(2).copied();
                    let allowed_read_only_frame = matches!(
                        frame_type,
                        Some(crate::ssh_share::FRAME_CREDIT | crate::ssh_share::FRAME_PING)
                    );
                    if (participant.read_only && !allowed_read_only_frame)
                        || share.send_to_agent(Bytes::from(frame)).await.is_err()
                    { break; }
                }
                Some(Ok(WsMessage::Ping(payload))) => {
                    if sender.send(WsMessage::Pong(payload)).await.is_err() { break; }
                }
                Some(Ok(WsMessage::Close(_))) | None | Some(Err(_)) => break,
                _ => {}
            },
            outgoing = from_agent.recv() => match outgoing {
                Ok(frame) => {
                    if sender.send(WsMessage::Binary(frame.to_vec())).await.is_err() { break; }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => break,
                Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
            }
        }
    }
    share.detach_participant(&cookie);
    let event =
        serde_json::json!({"type":"participant_disconnected", "participant_id":participant.id});
    let mut frame = vec![crate::ssh_share::FRAME_CONTROL];
    frame.extend_from_slice(event.to_string().as_bytes());
    let _ = share.send_to_agent(Bytes::from(frame)).await;
}

async fn create_tunnel(
    State(state): State<ControlApiState>,
    headers: HeaderMap,
    Json(payload): Json<CreateTunnelRequest>,
) -> Result<Response, ControlApiError> {
    let owner_id = authenticate_owner(&state, &headers)?;
    create_tunnel_for_owner(&state, headers, payload, owner_id)
}

fn create_tunnel_for_owner(
    state: &ControlApiState,
    headers: HeaderMap,
    payload: CreateTunnelRequest,
    owner_id: String,
) -> Result<Response, ControlApiError> {
    if payload.destination_port == 0 {
        return Err(ControlApiError::InvalidRequest("destination_port"));
    }

    let idempotency_key = idempotency_key(&headers)?;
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
    enforce_owner_mutation_rate_limit(
        &mut store,
        &owner_id,
        OwnerMutationAction::CreateTunnel,
        now,
    )?;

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

async fn ui_create_tunnel(
    State(state): State<ControlApiState>,
    mut headers: HeaderMap,
    Json(payload): Json<CreateTunnelRequest>,
) -> Result<Response, ControlApiError> {
    let result = (|| -> Result<Response, ControlApiError> {
        let owner_id = authenticate_ui_owner(&state, &headers, true)?;
        let log_headers = headers.clone();
        ensure_idempotency_key(&mut headers)?;
        let response = create_tunnel_for_owner(&state, headers, payload, owner_id.clone())?;
        emit_ui_action_log("ui.tunnel.create", &log_headers, &owner_id);
        Ok(response)
    })();
    let status = status_code_from_response_result(&result);
    record_ui_request_metric("/ui/api/tunnels", status.as_u16());
    record_ui_action_metric("ui.tunnel.create", status.as_u16());
    result
}

async fn ui_list_tunnels(
    State(state): State<ControlApiState>,
    headers: HeaderMap,
) -> Result<Json<ListTunnelsResponse>, ControlApiError> {
    let result = (|| -> Result<Json<ListTunnelsResponse>, ControlApiError> {
        let owner_id = authenticate_ui_owner(&state, &headers, false)?;
        let log_headers = headers.clone();
        let response = list_tunnels_for_owner(&state, owner_id.clone())?;
        emit_ui_action_log("ui.tunnel.list", &log_headers, &owner_id);
        Ok(response)
    })();
    let status = status_code_from_json_result(&result);
    record_ui_request_metric("/ui/api/tunnels", status.as_u16());
    record_ui_action_metric("ui.tunnel.list", status.as_u16());
    result
}

async fn list_tunnels(
    State(state): State<ControlApiState>,
    headers: HeaderMap,
) -> Result<Json<ListTunnelsResponse>, ControlApiError> {
    let owner_id = authenticate_owner(&state, &headers)?;
    list_tunnels_for_owner(&state, owner_id)
}

fn list_tunnels_for_owner(
    state: &ControlApiState,
    owner_id: String,
) -> Result<Json<ListTunnelsResponse>, ControlApiError> {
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
    let owner_id = authenticate_owner(&state, &headers)?;
    delete_tunnel_for_owner(&state, headers, tunnel_id, owner_id)
}

fn delete_tunnel_for_owner(
    state: &ControlApiState,
    headers: HeaderMap,
    tunnel_id: String,
    owner_id: String,
) -> Result<Response, ControlApiError> {
    let idempotency_key = idempotency_key(&headers)?;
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
        emit_delete_audit_trail(&headers, &owner_id, &tunnel_id, idempotency_key, "replayed");
        return render_idempotent_response(&replayed.response());
    }
    enforce_owner_mutation_rate_limit(
        &mut store,
        &owner_id,
        OwnerMutationAction::DeleteTunnel,
        now,
    )?;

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
                    owner_id.clone(),
                    existing_owner_id,
                    endpoint_name,
                ));
            emit_delete_audit_trail(
                &headers,
                &owner_id,
                &tunnel_id,
                idempotency_key,
                "owner_mismatch",
            );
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
            emit_delete_audit_trail(&headers, &owner_id, &tunnel_id, idempotency_key, "deleted");
            Ok(StatusCode::NO_CONTENT.into_response())
        }
        None => {
            emit_delete_audit_trail(
                &headers,
                &owner_id,
                &tunnel_id,
                idempotency_key,
                "not_found",
            );
            Err(ControlApiError::TunnelNotFound)
        }
    }
}

async fn ui_delete_tunnel(
    State(state): State<ControlApiState>,
    mut headers: HeaderMap,
    Path(tunnel_id): Path<String>,
) -> Result<Response, ControlApiError> {
    let result = (|| -> Result<Response, ControlApiError> {
        let owner_id = authenticate_ui_owner(&state, &headers, true)?;
        let log_headers = headers.clone();
        ensure_idempotency_key(&mut headers)?;
        let response = delete_tunnel_for_owner(&state, headers, tunnel_id, owner_id.clone())?;
        emit_ui_action_log("ui.tunnel.delete", &log_headers, &owner_id);
        Ok(response)
    })();
    let status = status_code_from_response_result(&result);
    record_ui_request_metric("/ui/api/tunnels/:tunnel_id", status.as_u16());
    record_ui_action_metric("ui.tunnel.delete", status.as_u16());
    result
}

async fn ui_session_login(
    State(state): State<ControlApiState>,
    headers: HeaderMap,
) -> Result<Response, ControlApiError> {
    let result = (|| -> Result<Response, ControlApiError> {
        let owner_id = authenticate_owner(&state, &headers)?;
        let owner_for_log = owner_id.clone();
        let log_headers = headers.clone();
        let secure_cookie = should_set_secure_cookie(&headers);
        let now = SystemTime::now();

        let mut store = state
            .store
            .lock()
            .map_err(|_| ControlApiError::StateUnavailable)?;
        let (session_id, csrf_token) = create_ui_session(&mut store, owner_id.clone(), now);

        let response_payload = UiSessionResponse {
            api_version: API_VERSION,
            owner_id,
            csrf_token,
        };
        Ok((
            StatusCode::OK,
            [(
                header::SET_COOKIE,
                build_ui_session_cookie(&session_id, secure_cookie),
            )],
            Json(response_payload),
        )
            .into_response())
        .map(|response| {
            emit_ui_action_log("ui.session.login", &log_headers, &owner_for_log);
            response
        })
    })();
    let status = status_code_from_response_result(&result);
    record_ui_request_metric("/ui/api/session/login", status.as_u16());
    record_ui_action_metric("ui.session.login", status.as_u16());
    result
}

async fn ui_session_logout(
    State(state): State<ControlApiState>,
    headers: HeaderMap,
) -> Result<Response, ControlApiError> {
    let result = (|| -> Result<Response, ControlApiError> {
        let log_headers = headers.clone();
        let secure_cookie = should_set_secure_cookie(&headers);
        let mut owner_for_log: Option<String> = None;
        if let Some(session_id) = ui_session_id_from_cookie(&headers) {
            let session = authenticate_ui_session(&state, &headers)?;
            let csrf = csrf_token(&headers)?;
            if csrf != session.csrf_token {
                return Err(ControlApiError::CsrfTokenInvalid);
            }
            owner_for_log = Some(session.owner_id);

            let mut store = state
                .store
                .lock()
                .map_err(|_| ControlApiError::StateUnavailable)?;
            store.ui_sessions.remove(&session_id);
        }

        Ok((
            StatusCode::NO_CONTENT,
            [(header::SET_COOKIE, clear_ui_session_cookie(secure_cookie))],
        )
            .into_response())
        .map(|response| {
            emit_ui_action_log(
                "ui.session.logout",
                &log_headers,
                owner_for_log.as_deref().unwrap_or("anonymous"),
            );
            response
        })
    })();
    let status = status_code_from_response_result(&result);
    record_ui_request_metric("/ui/api/session/logout", status.as_u16());
    record_ui_action_metric("ui.session.logout", status.as_u16());
    result
}

async fn ui_session_whoami(
    State(state): State<ControlApiState>,
    headers: HeaderMap,
) -> Result<Json<UiSessionResponse>, ControlApiError> {
    let result = (|| -> Result<Json<UiSessionResponse>, ControlApiError> {
        let session = authenticate_ui_session(&state, &headers)?;
        Ok(Json(UiSessionResponse {
            api_version: API_VERSION,
            owner_id: session.owner_id,
            csrf_token: session.csrf_token,
        }))
    })();
    let status = status_code_from_json_result(&result);
    record_ui_request_metric("/ui/api/session/whoami", status.as_u16());
    record_ui_action_metric("ui.session.whoami", status.as_u16());
    result
}

async fn ui_api_preflight() -> StatusCode {
    StatusCode::NO_CONTENT
}

async fn ui_api_cors_middleware(
    State(state): State<ControlApiState>,
    request: axum::extract::Request,
    next: Next,
) -> Response {
    if state.ui_cors_allowed_origins.is_empty() {
        return next.run(request).await;
    }

    let origin = request
        .headers()
        .get(header::ORIGIN)
        .and_then(|value| value.to_str().ok());

    let allowed_origin = origin.and_then(|value| {
        let normalized = normalize_origin(value.to_string())?;
        state
            .ui_cors_allowed_origins
            .iter()
            .find(|candidate| **candidate == normalized)
            .cloned()
    });

    let Some(allowed_origin) = allowed_origin else {
        if origin.is_some() {
            return (
                StatusCode::FORBIDDEN,
                "origin is not allowed for ui api route",
            )
                .into_response();
        }
        return next.run(request).await;
    };

    let mut response = if request.method() == Method::OPTIONS {
        StatusCode::NO_CONTENT.into_response()
    } else {
        next.run(request).await
    };
    apply_ui_api_cors_headers(&mut response, &allowed_origin);
    response
}

async fn validate_token(
    State(state): State<ControlApiState>,
    headers: HeaderMap,
) -> Result<Json<ValidateTokenResponse>, ControlApiError> {
    let owner_id = authenticate_owner(&state, &headers)?;
    Ok(validate_token_response(owner_id))
}

async fn ui_validate_token(
    State(state): State<ControlApiState>,
    headers: HeaderMap,
) -> Result<Json<ValidateTokenResponse>, ControlApiError> {
    let result = (|| -> Result<Json<ValidateTokenResponse>, ControlApiError> {
        let owner_id = authenticate_ui_owner(&state, &headers, false)?;
        Ok(validate_token_response(owner_id))
    })();
    let status = status_code_from_json_result(&result);
    record_ui_request_metric("/ui/api/tokens/validate", status.as_u16());
    record_ui_action_metric("ui.token.validate", status.as_u16());
    result
}

fn validate_token_response(owner_id: String) -> Json<ValidateTokenResponse> {
    Json(ValidateTokenResponse {
        api_version: API_VERSION,
        valid: true,
        owner_id,
    })
}

async fn proxy_tunnel_subdomain_request(
    State(state): State<ControlApiState>,
    OriginalUri(original_uri): OriginalUri,
    method: Method,
    headers: HeaderMap,
    body: Body,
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
    body: Body,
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
    body: Body,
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
    body: Body,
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
    let target_uri = target_url
        .parse()
        .map_err(|_| ControlApiError::TunnelForwardFailed)?;
    state
        .http_forwarder
        .forward(method, target_uri, &headers, body)
        .await
        .map_err(|_| ControlApiError::TunnelForwardFailed)
}

fn status_code_from_response_result(result: &Result<Response, ControlApiError>) -> StatusCode {
    match result {
        Ok(response) => response.status(),
        Err(error) => error.status_code(),
    }
}

fn status_code_from_json_result<T>(result: &Result<Json<T>, ControlApiError>) -> StatusCode {
    match result {
        Ok(_) => StatusCode::OK,
        Err(error) => error.status_code(),
    }
}

fn authenticate_ui_owner(
    state: &ControlApiState,
    headers: &HeaderMap,
    require_csrf_for_mutation: bool,
) -> Result<String, ControlApiError> {
    if ui_session_id_from_cookie(headers).is_none() {
        return authenticate_owner(state, headers);
    }

    let session = authenticate_ui_session(state, headers)?;
    if require_csrf_for_mutation {
        let csrf = csrf_token(headers)?;
        if csrf != session.csrf_token {
            return Err(ControlApiError::CsrfTokenInvalid);
        }
    }

    Ok(session.owner_id)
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

fn enforce_owner_mutation_rate_limit(
    store: &mut ControlStore,
    owner_id: &str,
    action: OwnerMutationAction,
    now: SystemTime,
) -> Result<(), ControlApiError> {
    let window_start = now
        .checked_sub(Duration::from_secs(
            OWNER_MUTATION_RATE_LIMIT_WINDOW_SECONDS,
        ))
        .unwrap_or(std::time::UNIX_EPOCH);
    let key = format!("{owner_id}:{}", action.as_str());
    let attempts = store.owner_mutation_attempts.entry(key).or_default();
    attempts.retain(|attempt_time| *attempt_time >= window_start);
    if attempts.len() >= action.limit() {
        return Err(ControlApiError::RateLimited);
    }
    attempts.push(now);
    Ok(())
}

fn ensure_idempotency_key(headers: &mut HeaderMap) -> Result<(), ControlApiError> {
    if headers.contains_key(IDEMPOTENCY_KEY_HEADER) {
        return Ok(());
    }

    let generated = format!("ui-{}", Ulid::new().to_string().to_ascii_lowercase());
    let value =
        HeaderValue::from_str(&generated).map_err(|_| ControlApiError::IdempotencyKeyInvalid)?;
    headers.insert(IDEMPOTENCY_KEY_HEADER, value);
    Ok(())
}

fn create_ui_session(
    store: &mut ControlStore,
    owner_id: String,
    now: SystemTime,
) -> (String, String) {
    let expires_at = now
        .checked_add(Duration::from_secs(UI_SESSION_MAX_AGE_SECONDS))
        .unwrap_or(now);

    loop {
        let session_id = Ulid::new().to_string().to_ascii_lowercase();
        if store.ui_sessions.contains_key(&session_id) {
            continue;
        }
        let csrf_token = Ulid::new().to_string().to_ascii_lowercase();
        store.ui_sessions.insert(
            session_id.clone(),
            UiSession {
                owner_id: owner_id.clone(),
                csrf_token: csrf_token.clone(),
                expires_at,
            },
        );
        return (session_id, csrf_token);
    }
}

fn authenticate_ui_session(
    state: &ControlApiState,
    headers: &HeaderMap,
) -> Result<UiSession, ControlApiError> {
    let session_id = ui_session_id_from_cookie(headers).ok_or(ControlApiError::SessionMissing)?;
    let now = SystemTime::now();
    let mut store = state
        .store
        .lock()
        .map_err(|_| ControlApiError::StateUnavailable)?;

    let session = store
        .ui_sessions
        .get(&session_id)
        .cloned()
        .ok_or(ControlApiError::SessionInvalid)?;
    if now >= session.expires_at {
        store.ui_sessions.remove(&session_id);
        return Err(ControlApiError::SessionExpired);
    }
    Ok(session)
}

fn csrf_token(headers: &HeaderMap) -> Result<&str, ControlApiError> {
    let raw = headers
        .get(UI_SESSION_CSRF_HEADER)
        .ok_or(ControlApiError::CsrfTokenMissing)?
        .to_str()
        .map_err(|_| ControlApiError::CsrfTokenInvalid)?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ControlApiError::CsrfTokenInvalid);
    }
    Ok(trimmed)
}

fn ui_session_id_from_cookie(headers: &HeaderMap) -> Option<String> {
    let jar = CookieJar::from_headers(headers);
    let value = jar.get(UI_SESSION_COOKIE_NAME)?.value().trim();
    if value.is_empty() {
        return None;
    }
    Some(value.to_string())
}

fn ssh_participant_cookie_from_headers(headers: &HeaderMap) -> Option<String> {
    let jar = CookieJar::from_headers(headers);
    let value = jar
        .get(SSH_PARTICIPANT_COOKIE_NAME)?
        .value()
        .trim()
        .to_string();
    if value.is_empty() {
        None
    } else {
        Some(value)
    }
}

fn build_ssh_participant_cookie(
    share_id: &str,
    value: &str,
    secure: bool,
    max_age_secs: u64,
) -> String {
    let mut cookie = Cookie::new(SSH_PARTICIPANT_COOKIE_NAME.to_string(), value.to_string());
    cookie.set_path(format!("/v1/ssh-shares/{share_id}"));
    cookie.set_http_only(true);
    cookie.set_same_site(SameSite::Strict);
    if secure {
        cookie.set_secure(true);
    }
    format!("{cookie}; Max-Age={max_age_secs}")
}

fn same_origin_request(headers: &HeaderMap) -> bool {
    let Some(origin) = headers
        .get(header::ORIGIN)
        .and_then(|value| value.to_str().ok())
    else {
        return false;
    };
    let Some(host) = original_host_header(headers) else {
        return false;
    };
    let Ok(origin_url) = reqwest::Url::parse(origin) else {
        return false;
    };
    let Some(origin_host) = origin_url.host_str() else {
        return false;
    };
    normalize_host(origin_host).as_deref() == normalize_host(host).as_deref()
}

fn original_host_header(headers: &HeaderMap) -> Option<&str> {
    headers
        .get("x-grip-original-host")
        .or_else(|| headers.get(header::HOST))
        .and_then(|value| value.to_str().ok())
}

fn map_ssh_share_error(error: SshShareError) -> ControlApiError {
    match error {
        SshShareError::NotFound => ControlApiError::SshShareNotFound,
        SshShareError::Expired => ControlApiError::SshShareExpired,
        SshShareError::NotOwner => ControlApiError::OwnerMismatch,
        SshShareError::InvalidCredential => ControlApiError::SshShareCredentialInvalid,
        SshShareError::AgentAlreadyConnected => ControlApiError::SshShareAgentAlreadyConnected,
        SshShareError::AgentDisconnected => ControlApiError::SshShareAgentDisconnected,
        SshShareError::StateUnavailable => ControlApiError::StateUnavailable,
    }
}

fn build_ui_session_cookie(session_id: &str, secure: bool) -> String {
    let mut cookie = Cookie::new(UI_SESSION_COOKIE_NAME.to_string(), session_id.to_string());
    cookie.set_path("/ui/api");
    cookie.set_http_only(true);
    cookie.set_same_site(SameSite::Lax);
    if secure {
        cookie.set_secure(true);
    }
    cookie.to_string()
}

fn clear_ui_session_cookie(secure: bool) -> String {
    let mut cookie = Cookie::new(UI_SESSION_COOKIE_NAME.to_string(), String::new());
    cookie.make_removal();
    cookie.set_path("/ui/api");
    cookie.set_http_only(true);
    cookie.set_same_site(SameSite::Lax);
    if secure {
        cookie.set_secure(true);
    }
    cookie.to_string()
}

fn should_set_secure_cookie(headers: &HeaderMap) -> bool {
    headers
        .get("x-forwarded-proto")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(',').next())
        .map(|value| value.trim().eq_ignore_ascii_case("https"))
        .unwrap_or(false)
}

fn emit_ui_action_log(event_name: &'static str, headers: &HeaderMap, owner_id: &str) {
    let request_id = header_value(headers, "x-request-id")
        .unwrap_or_else(|| Ulid::new().to_string().to_ascii_lowercase());
    let peer = header_value(headers, "x-forwarded-for")
        .or_else(|| header_value(headers, "x-real-ip"))
        .unwrap_or_else(|| "ui-api".to_string());
    if let Ok(context) = StructuredLogContext::try_new(
        request_id.as_str(),
        owner_id,
        0,
        peer.as_str(),
        "control-api-ui",
    ) {
        emit_structured_log_event(event_name, context, None);
    }
}

fn emit_delete_audit_trail(
    headers: &HeaderMap,
    owner_id: &str,
    tunnel_id: &str,
    idempotency_key: &str,
    outcome: &'static str,
) {
    let request_id = header_value(headers, "x-request-id")
        .unwrap_or_else(|| Ulid::new().to_string().to_ascii_lowercase());
    let peer = header_value(headers, "x-forwarded-for")
        .or_else(|| header_value(headers, "x-real-ip"))
        .unwrap_or_else(|| "control-api".to_string());

    tracing::info!(
        event_name = "audit.tunnel.delete",
        request_id = request_id.as_str(),
        owner_id = owner_id,
        tunnel_id = tunnel_id,
        idempotency_key = idempotency_key,
        outcome = outcome,
        peer = peer.as_str(),
        "destructive_action_audit"
    );
}

fn header_value(headers: &HeaderMap, name: &'static str) -> Option<String> {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(',').next())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
}

fn normalize_origin(origin: String) -> Option<String> {
    let normalized = origin
        .trim()
        .trim_end_matches('/')
        .to_ascii_lowercase()
        .to_string();
    if normalized.is_empty() {
        return None;
    }
    Some(normalized)
}

fn apply_ui_api_cors_headers(response: &mut Response, allowed_origin: &str) {
    if let Ok(value) = HeaderValue::from_str(allowed_origin) {
        response
            .headers_mut()
            .insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, value);
    }
    response
        .headers_mut()
        .insert(header::VARY, HeaderValue::from_static("Origin"));
    response.headers_mut().insert(
        header::ACCESS_CONTROL_ALLOW_METHODS,
        HeaderValue::from_static(UI_API_CORS_ALLOW_METHODS),
    );
    response.headers_mut().insert(
        header::ACCESS_CONTROL_ALLOW_HEADERS,
        HeaderValue::from_static(UI_API_CORS_ALLOW_HEADERS),
    );
    response.headers_mut().insert(
        header::ACCESS_CONTROL_ALLOW_CREDENTIALS,
        HeaderValue::from_static(UI_API_CORS_ALLOW_CREDENTIALS),
    );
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
    // Caddy's h2c transport may set the HTTP/2 authority to its upstream
    // address. Production Caddy overwrites this internal header from the
    // original request host before proxying; retain Host as the dev fallback.
    let host = original_host_header(headers)?;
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

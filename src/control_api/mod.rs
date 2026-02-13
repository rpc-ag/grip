use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::{Json, Router};
use miette::Diagnostic;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use subtle::ConstantTimeEq;
use thiserror::Error;

pub const API_VERSION: &str = "v1";

#[derive(Clone)]
pub struct ControlApiState {
    store: Arc<Mutex<ControlStore>>,
}

impl ControlApiState {
    pub fn with_seed_tokens<I>(tokens: I) -> Self
    where
        I: IntoIterator<Item = SeedToken>,
    {
        let token_records = tokens
            .into_iter()
            .map(|token| TokenRecord {
                owner_id: token.owner_id,
                token_hash: hash_token(&token.token),
            })
            .collect();

        Self {
            store: Arc::new(Mutex::new(ControlStore {
                next_tunnel_id: 1,
                tokens: token_records,
                tunnels: HashMap::new(),
            })),
        }
    }
}

pub fn router(state: ControlApiState) -> Router {
    Router::new()
        .route("/v1/tokens/validate", axum::routing::get(validate_token))
        .route(
            "/v1/tunnels",
            axum::routing::post(create_tunnel).get(list_tunnels),
        )
        .route(
            "/v1/tunnels/:tunnel_id",
            axum::routing::delete(delete_tunnel),
        )
        .with_state(state)
}

#[derive(Debug, Clone)]
pub struct SeedToken {
    pub owner_id: String,
    pub token: String,
}

#[derive(Debug)]
struct ControlStore {
    next_tunnel_id: u64,
    tokens: Vec<TokenRecord>,
    tunnels: HashMap<String, Tunnel>,
}

#[derive(Debug)]
struct TokenRecord {
    owner_id: String,
    token_hash: [u8; 32],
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

#[derive(Debug, Clone, Deserialize)]
pub struct CreateTunnelRequest {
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
    #[error("request body validation failed: {0}")]
    #[diagnostic(
        code(grip::control_api::invalid_request),
        help("Fix the invalid request field and retry.")
    )]
    InvalidRequest(&'static str),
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
}

impl ControlApiError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::TokenMissing => "CONTROL_TOKEN_MISSING",
            Self::TokenInvalid => "CONTROL_TOKEN_INVALID",
            Self::InvalidRequest(_) => "CONTROL_INVALID_REQUEST",
            Self::TunnelNotFound => "CONTROL_TUNNEL_NOT_FOUND",
            Self::OwnerMismatch => "CONTROL_OWNER_MISMATCH",
            Self::StateUnavailable => "CONTROL_STATE_UNAVAILABLE",
        }
    }

    pub fn help(&self) -> &'static str {
        match self {
            Self::TokenMissing => "Provide `Authorization: Bearer <token>` in the request.",
            Self::TokenInvalid => "Re-run login and retry with a valid token.",
            Self::InvalidRequest(_) => "Fix the invalid request field and retry.",
            Self::TunnelNotFound => "List tunnels and retry with an existing tunnel id.",
            Self::OwnerMismatch => "Use a token owned by the tunnel owner.",
            Self::StateUnavailable => {
                "Retry the request; if persistent, restart edge control-plane process."
            }
        }
    }

    pub fn status_code(&self) -> StatusCode {
        match self {
            Self::TokenMissing | Self::TokenInvalid => StatusCode::UNAUTHORIZED,
            Self::InvalidRequest(_) => StatusCode::BAD_REQUEST,
            Self::TunnelNotFound => StatusCode::NOT_FOUND,
            Self::OwnerMismatch => StatusCode::FORBIDDEN,
            Self::StateUnavailable => StatusCode::SERVICE_UNAVAILABLE,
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
) -> Result<(StatusCode, Json<CreateTunnelResponse>), ControlApiError> {
    if payload.name.trim().is_empty() {
        return Err(ControlApiError::InvalidRequest("name"));
    }
    if payload.destination_port == 0 {
        return Err(ControlApiError::InvalidRequest("destination_port"));
    }

    let owner_id = authenticate_owner(&state, &headers)?;
    let mut store = state
        .store
        .lock()
        .map_err(|_| ControlApiError::StateUnavailable)?;

    let tunnel_id = format!("tnl_{:08}", store.next_tunnel_id);
    store.next_tunnel_id += 1;

    let tunnel = Tunnel {
        id: tunnel_id.clone(),
        owner_id,
        name: payload.name,
        protocol: payload.protocol,
        destination_port: payload.destination_port,
    };

    store.tunnels.insert(tunnel_id, tunnel.clone());

    Ok((
        StatusCode::CREATED,
        Json(CreateTunnelResponse {
            api_version: API_VERSION,
            tunnel,
        }),
    ))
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
) -> Result<StatusCode, ControlApiError> {
    let owner_id = authenticate_owner(&state, &headers)?;
    let mut store = state
        .store
        .lock()
        .map_err(|_| ControlApiError::StateUnavailable)?;

    match store.tunnels.get(&tunnel_id) {
        Some(tunnel) if tunnel.owner_id != owner_id => Err(ControlApiError::OwnerMismatch),
        Some(_) => {
            store.tunnels.remove(&tunnel_id);
            Ok(StatusCode::NO_CONTENT)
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
    for record in &store.tokens {
        let is_match = record.token_hash.ct_eq(&token_hash).unwrap_u8() == 1;
        if is_match {
            matched_owner = Some(record.owner_id.clone());
        }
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

fn hash_token(token: &str) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(token.as_bytes());
    hasher.finalize().into()
}

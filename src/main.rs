use axum::body::{Body, Bytes};
use axum::extract::{OriginalUri, State};
use axum::http::{header, HeaderMap, Method, StatusCode, Uri};
use axum::response::Response;
use axum::routing::any;
use axum::Router;
use clap::Parser;
use grip::cli::validation::{validate, ValidatedCommand};
use grip::cli::Cli;
use grip::control_api::{CreateTunnelRequest, Tunnel, TunnelProtocol};
use grip::error::{CliRuntimeError, GripError};
use grip::runtime::task::spawn_task;
use grip::status::{render_live, render_plain, StatusSnapshot};
use miette::Report;
use serde::de::DeserializeOwned;
use serde::Deserialize;
use std::env;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const AUTH_TOKEN_ENV: &str = "GRIP_TOKEN";
const AUTH_TOKEN_FILE_ENV: &str = "GRIP_AUTH_TOKEN_FILE";
const TUNNEL_BASE_DOMAIN_ENV: &str = "GRIP_TUNNEL_BASE_DOMAIN";
const DEFAULT_TUNNEL_BASE_DOMAIN: &str = "grip.local";
const HTTP_EDGE_HEARTBEAT_INTERVAL_MS_ENV: &str = "GRIP_HTTP_EDGE_HEARTBEAT_INTERVAL_MS";
const DEFAULT_HTTP_EDGE_HEARTBEAT_INTERVAL_MS: u64 = 5_000;
const TCP_EDGE_HEARTBEAT_INTERVAL_MS_ENV: &str = "GRIP_TCP_EDGE_HEARTBEAT_INTERVAL_MS";
const DEFAULT_TCP_EDGE_HEARTBEAT_INTERVAL_MS: u64 = 5_000;

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            let exit_code = err.exit_code();
            eprintln!("{:?}", Report::new(err));
            ExitCode::from(exit_code)
        }
    }
}

async fn run() -> Result<(), GripError> {
    let cli = Cli::parse();
    let validated = validate(cli)?;
    let edge = EdgeClient::new(&validated.edge_base_url)?;
    let tunnel_base_domain = tunnel_base_domain();

    match validated.command {
        ValidatedCommand::Login(login) => {
            let token_info = edge.validate_token(&login.token).await?;
            persist_auth_token(&login.token)?;
            println!(
                "login succeeded (owner_id={}); edge={}",
                token_info.owner_id, edge.base_url
            );
        }
        ValidatedCommand::Http(http) => {
            let token = load_auth_token()?;
            if http.oneshot {
                let created = create_http_tunnel(
                    &edge,
                    &token,
                    http.port,
                    http.port,
                    &http.path,
                    http.tunnel_id.as_deref(),
                )
                .await?;
                println!(
                    "http tunnel created: id={} name={} local_port={}",
                    created.id, created.name, http.port
                );
                println!(
                    "forward test URL: {}",
                    edge.tunnel_public_url(&created.id, &http.path, &tunnel_base_domain)
                );
            } else {
                run_http_relay_session(
                    &edge,
                    &token,
                    http.port,
                    &http.path,
                    &tunnel_base_domain,
                    http.tunnel_id.as_deref(),
                )
                .await?;
            }
        }
        ValidatedCommand::Tcp(tcp) => {
            let token = load_auth_token()?;
            if tcp.oneshot {
                let created =
                    create_tcp_tunnel(&edge, &token, tcp.port, tcp.tunnel_id.as_deref()).await?;
                println!(
                    "tcp tunnel created: id={} name={} local_port={}",
                    created.id, created.name, created.destination_port
                );
            } else {
                run_tcp_tunnel_session(&edge, &token, tcp.port, tcp.tunnel_id.as_deref()).await?;
            }
        }
        ValidatedCommand::Status(status) => {
            let snapshot = StatusSnapshot::sample();
            if status.live {
                println!("{}", render_live(&snapshot))
            } else {
                println!("{}", render_plain(&snapshot))
            }
        }
        ValidatedCommand::Logout => {
            clear_auth_token()?;
            println!("logout succeeded");
        }
    }
    Ok(())
}

#[derive(Clone)]
struct EdgeClient {
    base_url: String,
    http: reqwest::Client,
}

impl EdgeClient {
    fn new(base_url: &str) -> Result<Self, GripError> {
        let parsed = reqwest::Url::parse(base_url.trim())
            .map_err(|_| CliRuntimeError::EdgeUrlInvalid(base_url.to_string()))?;
        if parsed.host_str().is_none() || !matches!(parsed.scheme(), "http" | "https") {
            return Err(CliRuntimeError::EdgeUrlInvalid(base_url.to_string()).into());
        }
        if parsed.path() != "/" || parsed.query().is_some() || parsed.fragment().is_some() {
            return Err(CliRuntimeError::EdgeUrlInvalid(base_url.to_string()).into());
        }

        Ok(Self {
            base_url: base_url.trim().trim_end_matches('/').to_string(),
            http: reqwest::Client::new(),
        })
    }

    async fn validate_token(&self, token: &str) -> Result<EdgeValidateTokenResponse, GripError> {
        let url = format!("{}/v1/tokens/validate", self.base_url);
        let response = self
            .send_with_retry("GET", &url, || self.http.get(&url).bearer_auth(token))
            .await?;
        decode_response(response, url).await
    }

    async fn create_tunnel(
        &self,
        token: &str,
        idempotency_key: &str,
        request: CreateTunnelRequest,
    ) -> Result<Tunnel, GripError> {
        let url = format!("{}/v1/tunnels", self.base_url);
        let response = self
            .send_with_retry("POST", &url, || {
                self.http
                    .post(&url)
                    .bearer_auth(token)
                    .header("Idempotency-Key", idempotency_key)
                    .json(&request)
            })
            .await?;

        let created: EdgeCreateTunnelResponse = decode_response(response, url).await?;
        Ok(created.tunnel)
    }

    async fn list_tunnels(&self, token: &str) -> Result<Vec<Tunnel>, GripError> {
        let url = format!("{}/v1/tunnels", self.base_url);
        let response = self
            .send_with_retry("GET", &url, || self.http.get(&url).bearer_auth(token))
            .await?;
        let listed: EdgeListTunnelsResponse = decode_response(response, url).await?;
        Ok(listed.tunnels)
    }

    async fn delete_tunnel(
        &self,
        token: &str,
        idempotency_key: &str,
        tunnel_id: &str,
    ) -> Result<(), GripError> {
        let url = format!("{}/v1/tunnels/{tunnel_id}", self.base_url);
        let response = self
            .send_with_retry("DELETE", &url, || {
                self.http
                    .delete(&url)
                    .bearer_auth(token)
                    .header("Idempotency-Key", idempotency_key)
            })
            .await?;
        decode_empty_response(response, url).await
    }

    async fn send_with_retry<F>(
        &self,
        method: &'static str,
        url: &str,
        make_request: F,
    ) -> Result<reqwest::Response, GripError>
    where
        F: Fn() -> reqwest::RequestBuilder,
    {
        let mut attempt = 0usize;
        loop {
            let started = Instant::now();
            match make_request().send().await {
                Ok(response) => {
                    eprintln!(
                        "[edge] {} {} -> {} ({} ms)",
                        method,
                        url,
                        response.status().as_u16(),
                        started.elapsed().as_millis()
                    );
                    return Ok(response);
                }
                Err(source) => {
                    eprintln!(
                        "[edge] {} {} -> transport_error ({} ms): {}",
                        method,
                        url,
                        started.elapsed().as_millis(),
                        source
                    );

                    if attempt == 0 && is_retriable_edge_error(&source) {
                        eprintln!(
                            "[edge] connection failed, reconnecting in 3s and retrying {} {}",
                            method, url
                        );
                        tokio::time::sleep(Duration::from_secs(3)).await;
                        attempt += 1;
                        continue;
                    }

                    return Err(CliRuntimeError::EdgeRequestFailed {
                        url: url.to_string(),
                        source,
                    }
                    .into());
                }
            }
        }
    }

    fn tunnel_public_url(&self, tunnel_id: &str, path: &str, tunnel_base_domain: &str) -> String {
        let scheme = reqwest::Url::parse(&self.base_url)
            .ok()
            .map(|parsed| parsed.scheme().to_string())
            .unwrap_or_else(|| "http".to_string());
        format!("{scheme}://{tunnel_id}.{tunnel_base_domain}{path}")
    }
}

async fn create_http_tunnel(
    edge: &EdgeClient,
    token: &str,
    local_port: u16,
    destination_port: u16,
    path: &str,
    tunnel_id: Option<&str>,
) -> Result<Tunnel, GripError> {
    let idempotency_key = unique_idempotency_key(
        "http-create",
        &[
            local_port.to_string(),
            destination_port.to_string(),
            path.to_string(),
            tunnel_id.unwrap_or_default().to_string(),
        ],
    );
    edge.create_tunnel(
        token,
        &idempotency_key,
        CreateTunnelRequest {
            tunnel_id: tunnel_id.map(ToOwned::to_owned),
            name: format!("http-{}", local_port),
            protocol: TunnelProtocol::Http,
            destination_port,
        },
    )
    .await
}

async fn create_tcp_tunnel(
    edge: &EdgeClient,
    token: &str,
    local_port: u16,
    tunnel_id: Option<&str>,
) -> Result<Tunnel, GripError> {
    let idempotency_key = unique_idempotency_key(
        "tcp-create",
        &[
            local_port.to_string(),
            tunnel_id.unwrap_or_default().to_string(),
        ],
    );
    edge.create_tunnel(
        token,
        &idempotency_key,
        CreateTunnelRequest {
            tunnel_id: tunnel_id.map(ToOwned::to_owned),
            name: format!("tcp-{}", local_port),
            protocol: TunnelProtocol::Tcp,
            destination_port: local_port,
        },
    )
    .await
}

async fn decode_response<T>(response: reqwest::Response, url: String) -> Result<T, GripError>
where
    T: DeserializeOwned,
{
    let status = response.status();
    if !status.is_success() {
        let body = response
            .text()
            .await
            .unwrap_or_else(|_| "<unreadable response body>".to_string());
        return Err(CliRuntimeError::EdgeResponseInvalid {
            status: status.as_u16(),
            url,
            body,
        }
        .into());
    }

    response
        .json::<T>()
        .await
        .map_err(|source| CliRuntimeError::EdgeRequestFailed { url, source }.into())
}

async fn decode_empty_response(response: reqwest::Response, url: String) -> Result<(), GripError> {
    let status = response.status();
    if !status.is_success() {
        let body = response
            .text()
            .await
            .unwrap_or_else(|_| "<unreadable response body>".to_string());
        return Err(CliRuntimeError::EdgeResponseInvalid {
            status: status.as_u16(),
            url,
            body,
        }
        .into());
    }

    Ok(())
}

#[derive(Clone)]
struct HttpRelayState {
    upstream_base_url: String,
    http: reqwest::Client,
}

async fn run_http_relay_session(
    edge: &EdgeClient,
    token: &str,
    local_port: u16,
    path: &str,
    tunnel_base_domain: &str,
    tunnel_id: Option<&str>,
) -> Result<(), GripError> {
    let relay_bind_address = "0.0.0.0:0";
    let relay_listener = tokio::net::TcpListener::bind(relay_bind_address)
        .await
        .map_err(|source| CliRuntimeError::HttpRelayBindFailed {
            address: relay_bind_address.to_string(),
            source,
        })?;
    let relay_port = relay_listener
        .local_addr()
        .map_err(|source| CliRuntimeError::HttpRelayBindFailed {
            address: relay_bind_address.to_string(),
            source,
        })?
        .port();

    let created = create_http_tunnel(edge, token, local_port, relay_port, path, tunnel_id).await?;

    println!(
        "http tunnel created: id={} name={} local_port={} relay_port={}",
        created.id, created.name, local_port, relay_port
    );
    println!(
        "forward test URL: {}",
        edge.tunnel_public_url(&created.id, path, tunnel_base_domain)
    );
    println!(
        "relay session active: edge -> relay:{} -> 127.0.0.1:{} (Ctrl-C to stop)",
        relay_port, local_port
    );

    let relay_app = Router::new()
        .route("/", any(relay_http_request))
        .route("/*tail", any(relay_http_request))
        .with_state(HttpRelayState {
            upstream_base_url: format!("http://127.0.0.1:{local_port}"),
            http: reqwest::Client::new(),
        });

    let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel::<()>();
    let mut relay_task = spawn_task("cli_http_relay_server", async move {
        axum::serve(relay_listener, relay_app)
            .with_graceful_shutdown(async move {
                let _ = shutdown_rx.await;
            })
            .await
    });
    let mut edge_heartbeat = tokio::time::interval(http_edge_heartbeat_interval());
    edge_heartbeat.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    edge_heartbeat.tick().await;

    loop {
        tokio::select! {
            signal = tokio::signal::ctrl_c() => {
                signal.map_err(|source| CliRuntimeError::SignalWaitFailed { source })?;
                break;
            }
            relay_outcome = &mut relay_task => {
                let relay_outcome =
                    relay_outcome.map_err(|source| CliRuntimeError::HttpRelayJoinFailed { source })?;
                relay_outcome.map_err(|source| CliRuntimeError::HttpRelayServeFailed { source })?;
                return Err(CliRuntimeError::HttpRelayStoppedUnexpectedly.into());
            }
            _ = edge_heartbeat.tick() => {
                if let Err(error) = ensure_http_tunnel_registered(
                    edge,
                    token,
                    local_port,
                    relay_port,
                    path,
                    &created.id,
                ).await {
                    eprintln!(
                        "warning: tunnel heartbeat check failed for {}: {}",
                        created.id, error
                    );
                }
            }
        }
    }

    let _ = shutdown_tx.send(());
    let relay_outcome = relay_task
        .await
        .map_err(|source| CliRuntimeError::HttpRelayJoinFailed { source })?;
    relay_outcome.map_err(|source| CliRuntimeError::HttpRelayServeFailed { source })?;

    let delete_idempotency_key = unique_idempotency_key("http-delete", &[created.id.clone()]);
    if let Err(error) = edge
        .delete_tunnel(token, &delete_idempotency_key, &created.id)
        .await
    {
        eprintln!(
            "warning: failed to delete tunnel {} on shutdown: {}",
            created.id, error
        );
    } else {
        println!("http tunnel deleted: id={}", created.id);
    }

    Ok(())
}

async fn run_tcp_tunnel_session(
    edge: &EdgeClient,
    token: &str,
    local_port: u16,
    tunnel_id: Option<&str>,
) -> Result<(), GripError> {
    let created = create_tcp_tunnel(edge, token, local_port, tunnel_id).await?;
    println!(
        "tcp tunnel created: id={} name={} local_port={}",
        created.id, created.name, created.destination_port
    );
    println!(
        "tcp session active: control-plane heartbeat enabled for local_port={} (Ctrl-C to stop)",
        local_port
    );

    let mut edge_heartbeat = tokio::time::interval(tcp_edge_heartbeat_interval());
    edge_heartbeat.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    edge_heartbeat.tick().await;

    loop {
        tokio::select! {
            signal = tokio::signal::ctrl_c() => {
                signal.map_err(|source| CliRuntimeError::SignalWaitFailed { source })?;
                break;
            }
            _ = edge_heartbeat.tick() => {
                if let Err(error) = ensure_tcp_tunnel_registered(edge, token, local_port, &created.id).await {
                    eprintln!(
                        "warning: tcp tunnel heartbeat check failed for {}: {}",
                        created.id, error
                    );
                }
            }
        }
    }

    let delete_idempotency_key = unique_idempotency_key("tcp-delete", &[created.id.clone()]);
    if let Err(error) = edge
        .delete_tunnel(token, &delete_idempotency_key, &created.id)
        .await
    {
        eprintln!(
            "warning: failed to delete tcp tunnel {} on shutdown: {}",
            created.id, error
        );
    } else {
        println!("tcp tunnel deleted: id={}", created.id);
    }

    Ok(())
}

async fn relay_http_request(
    State(state): State<HttpRelayState>,
    OriginalUri(original_uri): OriginalUri,
    method: Method,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, StatusCode> {
    let target_url = format!(
        "{}{}",
        state.upstream_base_url,
        uri_path_and_query(&original_uri)
    );
    let method_name = method.as_str().to_string();
    let started = Instant::now();
    let mut upstream_request = state.http.request(method, &target_url).body(body);
    for (name, value) in &headers {
        if name == header::HOST || is_hop_by_hop_header(name.as_str()) {
            continue;
        }
        upstream_request = upstream_request.header(name, value);
    }

    let upstream_response = match upstream_request.send().await {
        Ok(response) => response,
        Err(source) => {
            eprintln!(
                "[relay] {} {} -> transport_error ({} ms): {}",
                method_name,
                target_url,
                started.elapsed().as_millis(),
                source
            );
            return Err(StatusCode::BAD_GATEWAY);
        }
    };
    let status = StatusCode::from_u16(upstream_response.status().as_u16())
        .map_err(|_| StatusCode::BAD_GATEWAY)?;
    eprintln!(
        "[relay] {} {} -> {} ({} ms)",
        method_name,
        target_url,
        status.as_u16(),
        started.elapsed().as_millis()
    );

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
        .map_err(|_| StatusCode::BAD_GATEWAY)?;
    response_builder
        .body(Body::from(response_body))
        .map_err(|_| StatusCode::BAD_GATEWAY)
}

async fn ensure_http_tunnel_registered(
    edge: &EdgeClient,
    token: &str,
    local_port: u16,
    relay_port: u16,
    path: &str,
    tunnel_id: &str,
) -> Result<(), GripError> {
    let tunnels = edge.list_tunnels(token).await?;
    let is_registered = tunnels.iter().any(|tunnel| tunnel.id == tunnel_id);
    if is_registered {
        return Ok(());
    }

    eprintln!(
        "[edge] tunnel {} is not registered on control plane, reconnecting",
        tunnel_id
    );
    let recreated =
        create_http_tunnel(edge, token, local_port, relay_port, path, Some(tunnel_id)).await?;
    println!(
        "http tunnel reconnected: id={} name={} local_port={} relay_port={}",
        recreated.id, recreated.name, local_port, relay_port
    );
    Ok(())
}

async fn ensure_tcp_tunnel_registered(
    edge: &EdgeClient,
    token: &str,
    local_port: u16,
    tunnel_id: &str,
) -> Result<(), GripError> {
    let tunnels = edge.list_tunnels(token).await?;
    let is_registered = tunnels.iter().any(|tunnel| tunnel.id == tunnel_id);
    if is_registered {
        return Ok(());
    }

    eprintln!(
        "[edge] tcp tunnel {} is not registered on control plane, reconnecting",
        tunnel_id
    );
    let recreated = create_tcp_tunnel(edge, token, local_port, Some(tunnel_id)).await?;
    println!(
        "tcp tunnel reconnected: id={} name={} local_port={}",
        recreated.id, recreated.name, local_port
    );
    Ok(())
}

fn uri_path_and_query(uri: &Uri) -> String {
    uri.path_and_query()
        .map(|path_and_query| path_and_query.as_str().to_string())
        .unwrap_or_else(|| "/".to_string())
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

fn is_retriable_edge_error(error: &reqwest::Error) -> bool {
    error.is_connect() || error.is_timeout() || (error.status().is_none() && !error.is_builder())
}

#[derive(Debug, Deserialize)]
struct EdgeCreateTunnelResponse {
    tunnel: Tunnel,
}

#[derive(Debug, Deserialize)]
struct EdgeListTunnelsResponse {
    tunnels: Vec<Tunnel>,
}

#[derive(Debug, Deserialize)]
struct EdgeValidateTokenResponse {
    owner_id: String,
}

fn persist_auth_token(token: &str) -> Result<(), GripError> {
    let path = auth_token_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|source| {
            CliRuntimeError::AuthTokenStoreFailed {
                path: path.display().to_string(),
                source,
            }
        })?;
    }
    std::fs::write(&path, format!("{}\n", token.trim())).map_err(|source| {
        CliRuntimeError::AuthTokenStoreFailed {
            path: path.display().to_string(),
            source,
        }
    })?;
    Ok(())
}

fn load_auth_token() -> Result<String, GripError> {
    if let Ok(value) = env::var(AUTH_TOKEN_ENV) {
        let trimmed = value.trim().to_string();
        if trimmed.is_empty() {
            return Err(CliRuntimeError::AuthTokenEmpty.into());
        }
        return Ok(trimmed);
    }

    let path = auth_token_path();
    let raw = std::fs::read_to_string(&path).map_err(|source| {
        if source.kind() == std::io::ErrorKind::NotFound {
            CliRuntimeError::AuthTokenMissing
        } else {
            CliRuntimeError::AuthTokenReadFailed {
                path: path.display().to_string(),
                source,
            }
        }
    })?;
    let trimmed = raw.trim().to_string();
    if trimmed.is_empty() {
        return Err(CliRuntimeError::AuthTokenEmpty.into());
    }
    Ok(trimmed)
}

fn clear_auth_token() -> Result<(), GripError> {
    let path = auth_token_path();
    if !path.exists() {
        return Ok(());
    }
    std::fs::remove_file(&path).map_err(|source| CliRuntimeError::AuthTokenClearFailed {
        path: path.display().to_string(),
        source,
    })?;
    Ok(())
}

fn auth_token_path() -> PathBuf {
    if let Ok(value) = env::var(AUTH_TOKEN_FILE_ENV) {
        let trimmed = value.trim();
        if !trimmed.is_empty() {
            return Path::new(trimmed).to_path_buf();
        }
    }

    if let Ok(home) = env::var("HOME") {
        let trimmed = home.trim();
        if !trimmed.is_empty() {
            return Path::new(trimmed).join(".grip").join("token");
        }
    }

    PathBuf::from(".grip-token")
}

fn tunnel_base_domain() -> String {
    env::var(TUNNEL_BASE_DOMAIN_ENV)
        .ok()
        .map(|value| value.trim().trim_matches('.').to_ascii_lowercase())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| DEFAULT_TUNNEL_BASE_DOMAIN.to_string())
}

fn unique_idempotency_key(prefix: &str, fields: &[String]) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let suffix = if fields.is_empty() {
        String::new()
    } else {
        format!("-{}", fields.join("-"))
    };
    format!("grip-{prefix}{suffix}-{nanos}")
}

fn http_edge_heartbeat_interval() -> Duration {
    env::var(HTTP_EDGE_HEARTBEAT_INTERVAL_MS_ENV)
        .ok()
        .and_then(|value| value.trim().parse::<u64>().ok())
        .filter(|value| *value > 0)
        .map(Duration::from_millis)
        .unwrap_or_else(|| Duration::from_millis(DEFAULT_HTTP_EDGE_HEARTBEAT_INTERVAL_MS))
}

fn tcp_edge_heartbeat_interval() -> Duration {
    env::var(TCP_EDGE_HEARTBEAT_INTERVAL_MS_ENV)
        .ok()
        .and_then(|value| value.trim().parse::<u64>().ok())
        .filter(|value| *value > 0)
        .map(Duration::from_millis)
        .unwrap_or_else(|| Duration::from_millis(DEFAULT_TCP_EDGE_HEARTBEAT_INTERVAL_MS))
}

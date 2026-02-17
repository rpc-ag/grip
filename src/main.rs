use clap::Parser;
use grip::cli::validation::{validate, ValidatedCommand};
use grip::cli::Cli;
use grip::control_api::{CreateTunnelRequest, Tunnel, TunnelProtocol};
use grip::error::{CliRuntimeError, GripError};
use grip::status::{render_live, render_plain, StatusSnapshot};
use miette::Report;
use serde::de::DeserializeOwned;
use serde::Deserialize;
use std::env;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

const AUTH_TOKEN_ENV: &str = "GRIP_TOKEN";
const AUTH_TOKEN_FILE_ENV: &str = "GRIP_AUTH_TOKEN_FILE";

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
            let idempotency_key =
                unique_idempotency_key("http-create", &[http.port.to_string(), http.path.clone()]);
            let created = edge
                .create_tunnel(
                    &token,
                    &idempotency_key,
                    CreateTunnelRequest {
                        name: format!("http-{}", http.port),
                        protocol: TunnelProtocol::Http,
                        destination_port: http.port,
                    },
                )
                .await?;
            println!(
                "http tunnel created: id={} name={} local_port={}",
                created.id, created.name, created.destination_port
            );
            println!(
                "forward test URL: {}/tunnel/{}{}",
                edge.base_url, created.id, http.path
            );
        }
        ValidatedCommand::Tcp(tcp) => {
            let token = load_auth_token()?;
            let idempotency_key = unique_idempotency_key("tcp-create", &[tcp.port.to_string()]);
            let created = edge
                .create_tunnel(
                    &token,
                    &idempotency_key,
                    CreateTunnelRequest {
                        name: format!("tcp-{}", tcp.port),
                        protocol: TunnelProtocol::Tcp,
                        destination_port: tcp.port,
                    },
                )
                .await?;
            println!(
                "tcp tunnel created: id={} name={} local_port={}",
                created.id, created.name, created.destination_port
            );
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
            .http
            .get(&url)
            .bearer_auth(token)
            .send()
            .await
            .map_err(|source| CliRuntimeError::EdgeRequestFailed {
                url: url.clone(),
                source,
            })?;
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
            .http
            .post(&url)
            .bearer_auth(token)
            .header("Idempotency-Key", idempotency_key)
            .json(&request)
            .send()
            .await
            .map_err(|source| CliRuntimeError::EdgeRequestFailed {
                url: url.clone(),
                source,
            })?;

        let created: EdgeCreateTunnelResponse = decode_response(response, url).await?;
        Ok(created.tunnel)
    }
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

#[derive(Debug, Deserialize)]
struct EdgeCreateTunnelResponse {
    tunnel: Tunnel,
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

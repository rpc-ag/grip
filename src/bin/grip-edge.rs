use std::path::Path;

use axum::http::StatusCode;
use axum::routing::get;
use grip::control_api::{self, SeedToken};
use grip::metrics::metrics_handler;
use grip::profile::resolve_profile;
use grip::runtime::observability::{
    emit_structured_log_event, init_tracing_subscriber, StructuredLogContext,
};
use grip::runtime::task::{spawn_task, ROOT_PARENT_ID};

const DEFAULT_LISTEN_ADDR: &str = "0.0.0.0:8787";
const DEFAULT_SEED_OWNER_ID: &str = "dev-owner";
const DEFAULT_SEED_TOKEN: &str = "dev-token";
const DEFAULT_TUNNEL_FORWARD_HOST_LOCAL: &str = "127.0.0.1";
const DEFAULT_TUNNEL_FORWARD_HOST_DOCKER: &str = "host.docker.internal";
const DEFAULT_TUNNEL_BASE_DOMAIN: &str = "grip.local";
const UI_CORS_ALLOW_ORIGINS_ENV: &str = "GRIP_UI_CORS_ALLOW_ORIGINS";

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = EdgeConfig::from_env();
    let resolved_profile = resolve_profile(None)?;
    let tracing_subscriber = init_tracing_subscriber(resolved_profile.profile)?;
    let startup_context = StructuredLogContext::try_new(
        "edge-startup",
        "control-plane",
        0,
        &config.listen_addr,
        ROOT_PARENT_ID,
    )
    .map_err(|source| format!("invalid startup structured log context: {source}"))?;
    emit_structured_log_event("edge.startup", startup_context, Some(&config.seed_token));

    if tracing_subscriber.console_enabled {
        let source = tracing_subscriber
            .console_source
            .map(|value| value.as_str())
            .unwrap_or("unknown");
        eprintln!(
            "tokio-console runtime diagnostics enabled (source={source}); attach with `tokio-console`."
        );
    }

    let state = control_api::ControlApiState::with_seed_tokens_and_routing(
        [SeedToken {
            owner_id: config.seed_owner_id,
            token: config.seed_token,
        }],
        config.tunnel_forward_host,
        config.tunnel_base_domain,
    )
    .with_ui_cors_allowed_origins(config.ui_cors_allowed_origins);
    let app = control_api::router(state)
        .route("/healthz", get(healthz))
        .route("/metrics", get(metrics_handler));

    let listener = tokio::net::TcpListener::bind(&config.listen_addr).await?;
    println!("grip-edge listening on {}", config.listen_addr);
    let server = spawn_task("edge_http_server", async move {
        axum::serve(listener, app).await
    });
    let serve_result = server
        .await
        .map_err(|join_error| format!("edge_http_server task failed: {join_error}"))?;
    serve_result?;
    Ok(())
}

async fn healthz() -> (StatusCode, &'static str) {
    if control_api::ui_adapter_ready() {
        (StatusCode::OK, "ok")
    } else {
        (StatusCode::SERVICE_UNAVAILABLE, "ui adapter not ready")
    }
}

#[derive(Debug, Clone)]
struct EdgeConfig {
    listen_addr: String,
    seed_owner_id: String,
    seed_token: String,
    tunnel_forward_host: String,
    tunnel_base_domain: String,
    ui_cors_allowed_origins: Vec<String>,
}

impl EdgeConfig {
    fn from_env() -> Self {
        let default_tunnel_forward_host = if Path::new("/.dockerenv").exists() {
            DEFAULT_TUNNEL_FORWARD_HOST_DOCKER
        } else {
            DEFAULT_TUNNEL_FORWARD_HOST_LOCAL
        };

        Self {
            listen_addr: env_or_default("GRIP_EDGE_LISTEN_ADDR", DEFAULT_LISTEN_ADDR),
            seed_owner_id: env_or_default("GRIP_SEED_OWNER_ID", DEFAULT_SEED_OWNER_ID),
            seed_token: env_or_default("GRIP_SEED_TOKEN", DEFAULT_SEED_TOKEN),
            tunnel_forward_host: env_or_default(
                "GRIP_TUNNEL_FORWARD_HOST",
                default_tunnel_forward_host,
            ),
            tunnel_base_domain: env_or_default(
                "GRIP_TUNNEL_BASE_DOMAIN",
                DEFAULT_TUNNEL_BASE_DOMAIN,
            ),
            ui_cors_allowed_origins: env_csv(UI_CORS_ALLOW_ORIGINS_ENV),
        }
    }
}

fn env_or_default(key: &str, default: &str) -> String {
    std::env::var(key)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| default.to_string())
}

fn env_csv(key: &str) -> Vec<String> {
    std::env::var(key)
        .ok()
        .map(|value| {
            value
                .split(',')
                .map(str::trim)
                .filter(|item| !item.is_empty())
                .map(ToOwned::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

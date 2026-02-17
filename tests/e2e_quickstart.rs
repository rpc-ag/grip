use axum::body::{to_bytes, Body};
use axum::http::{Method, Request, StatusCode};
use axum::routing::get;
use axum::Router;
use grip::control_api::{self, SeedToken};
use grip::ingress::{IngressResolution, IngressRouter, RouteTarget};
use serde_json::json;
use std::collections::HashMap;
use tower::ServiceExt;

#[tokio::test]
async fn quickstart_flow_creates_tunnel_and_routes_public_http_to_local_service() {
    let local_port = 3000;
    let mut local_services = HashMap::new();
    local_services.insert(
        local_port,
        Router::new().route("/healthz", get(|| async { "quickstart-local-ok" })),
    );

    let state = control_api::ControlApiState::with_seed_tokens([SeedToken {
        owner_id: "quickstart-user".to_string(),
        token: "quickstart-token".to_string(),
    }]);
    let app = control_api::router(state);

    let create = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/v1/tunnels")
                .header("content-type", "application/json")
                .header("authorization", "Bearer quickstart-token")
                .header("idempotency-key", "quickstart-create-tunnel-1")
                .body(Body::from(
                    json!({
                        "name": "quickstart-app",
                        "protocol": "http",
                        "destination_port": local_port
                    })
                    .to_string(),
                ))
                .expect("request should be valid"),
        )
        .await
        .expect("create tunnel request should succeed");
    assert_eq!(create.status(), StatusCode::CREATED);

    let created = read_json(create).await;
    let tunnel_name = created["tunnel"]["name"]
        .as_str()
        .expect("created tunnel name should be present");
    let tunnel_id = created["tunnel"]["id"]
        .as_str()
        .expect("created tunnel id should be present");
    let destination_port = created["tunnel"]["destination_port"]
        .as_u64()
        .expect("created destination port should be present");
    assert_eq!(destination_port as u16, local_port);

    let public_host = format!("{tunnel_name}.shared.grip.test");
    let mut ingress = IngressRouter::default();
    ingress.register_http_exact(
        public_host.as_str(),
        "/",
        RouteTarget::online(tunnel_id, destination_port as u16),
    );

    let forwarded =
        forward_public_http_request(&ingress, &local_services, &public_host, "/healthz")
            .await
            .expect("public request should route to local service");
    assert_eq!(forwarded.status(), StatusCode::OK);
    let body = to_bytes(forwarded.into_body(), usize::MAX)
        .await
        .expect("forwarded body should be readable");
    assert_eq!(
        std::str::from_utf8(&body).expect("response body should be utf8"),
        "quickstart-local-ok"
    );
}

async fn forward_public_http_request(
    ingress: &IngressRouter,
    local_services: &HashMap<u16, Router>,
    host: &str,
    path: &str,
) -> Result<axum::response::Response, String> {
    let target = match ingress.resolve_http(host, path) {
        IngressResolution::Online(target) => target,
        IngressResolution::Offline(offline) => {
            return Err(format!(
                "tunnel `{}` offline: {}",
                offline.tunnel_id, offline.reason
            ))
        }
        IngressResolution::NotFound => return Err("no ingress route matched".to_string()),
    };

    let local_service = local_services
        .get(&target.destination_port)
        .ok_or_else(|| format!("missing local service on port {}", target.destination_port))?;

    local_service
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(path)
                .header("host", host)
                .body(Body::empty())
                .expect("forwarded request should be valid"),
        )
        .await
        .map_err(|err| format!("forwarded request failed: {err}"))
}

async fn read_json(response: axum::response::Response) -> serde_json::Value {
    let bytes = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("response body should be readable");
    serde_json::from_slice(&bytes).expect("response body should be valid JSON")
}

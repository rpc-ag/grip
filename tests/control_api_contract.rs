use axum::body::{to_bytes, Body};
use axum::http::{Method, Request, StatusCode};
use grip::control_api::{self, SeedToken};
use serde_json::json;
use serde_json::Value;
use tower::ServiceExt;

fn app() -> axum::Router {
    let state = control_api::ControlApiState::with_seed_tokens([
        SeedToken {
            owner_id: "alice".to_string(),
            token: "alice-token".to_string(),
        },
        SeedToken {
            owner_id: "bob".to_string(),
            token: "bob-token".to_string(),
        },
    ]);
    control_api::router(state)
}

#[tokio::test]
async fn validate_token_endpoint_contract_success_and_error_envelope() {
    let app = app();

    let ok = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/v1/tokens/validate")
                .header("authorization", "Bearer alice-token")
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(ok.status(), StatusCode::OK);
    let ok_json = read_json(ok).await;
    assert_eq!(ok_json["api_version"], "v1");
    assert_eq!(ok_json["valid"], true);
    assert_eq!(ok_json["owner_id"], "alice");

    let missing = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/v1/tokens/validate")
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(missing.status(), StatusCode::UNAUTHORIZED);
    let missing_json = read_json(missing).await;
    assert_error_envelope(&missing_json, "CONTROL_TOKEN_MISSING");
}

#[tokio::test]
async fn tunnel_lifecycle_endpoints_contract_create_list_and_delete() {
    let app = app();
    let requested_tunnel_id = "01khnmrv31bsawtp3k4t0p44dv";

    let create = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/v1/tunnels")
                .header("content-type", "application/json")
                .header("authorization", "Bearer alice-token")
                .header("idempotency-key", "contract-create-frontend-1")
                .body(Body::from(
                    json!({
                        "tunnel_id": requested_tunnel_id,
                        "name": "frontend",
                        "protocol": "http",
                        "destination_port": 3000
                    })
                    .to_string(),
                ))
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(create.status(), StatusCode::CREATED);
    let created_json = read_json(create).await;
    assert_eq!(created_json["api_version"], "v1");
    assert!(created_json["tunnel"]["id"]
        .as_str()
        .is_some_and(|value| !value.is_empty()));
    assert_eq!(created_json["tunnel"]["owner_id"], "alice");
    assert_eq!(created_json["tunnel"]["name"], "frontend");
    assert_eq!(created_json["tunnel"]["protocol"], "http");
    assert_eq!(created_json["tunnel"]["destination_port"], 3000);
    let tunnel_id = created_json["tunnel"]["id"]
        .as_str()
        .expect("id should be present")
        .to_string();
    assert_eq!(tunnel_id, requested_tunnel_id);
    assert!(
        is_ulid_like(&tunnel_id),
        "expected tunnel id to be ULID-like, got `{tunnel_id}`"
    );

    let list = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/v1/tunnels")
                .header("authorization", "Bearer alice-token")
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(list.status(), StatusCode::OK);
    let list_json = read_json(list).await;
    assert_eq!(list_json["api_version"], "v1");
    let tunnels = list_json["tunnels"]
        .as_array()
        .expect("tunnels should be an array");
    assert_eq!(tunnels.len(), 1);
    assert_eq!(tunnels[0]["id"], tunnel_id);

    let delete = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri(format!("/v1/tunnels/{tunnel_id}"))
                .header("authorization", "Bearer alice-token")
                .header("idempotency-key", "contract-delete-frontend-1")
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(delete.status(), StatusCode::NO_CONTENT);
    let body = to_bytes(delete.into_body(), usize::MAX)
        .await
        .expect("delete response body should be readable");
    assert!(body.is_empty());

    let list_after_delete = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/v1/tunnels")
                .header("authorization", "Bearer alice-token")
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(list_after_delete.status(), StatusCode::OK);
    let list_after_delete_json = read_json(list_after_delete).await;
    assert_eq!(list_after_delete_json["api_version"], "v1");
    assert_eq!(
        list_after_delete_json["tunnels"]
            .as_array()
            .expect("tunnels should be an array")
            .len(),
        0
    );
}

#[tokio::test]
async fn tunnel_lifecycle_error_contract_forbidden_and_not_found() {
    let app = app();

    let create = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/v1/tunnels")
                .header("content-type", "application/json")
                .header("authorization", "Bearer alice-token")
                .header("idempotency-key", "contract-create-db-1")
                .body(Body::from(
                    json!({
                        "name": "db",
                        "protocol": "tcp",
                        "destination_port": 5432
                    })
                    .to_string(),
                ))
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    let created_json = read_json(create).await;
    let tunnel_id = created_json["tunnel"]["id"]
        .as_str()
        .expect("id should be present");

    let forbidden = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri(format!("/v1/tunnels/{tunnel_id}"))
                .header("authorization", "Bearer bob-token")
                .header("idempotency-key", "contract-delete-db-owner-mismatch-1")
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(forbidden.status(), StatusCode::FORBIDDEN);
    let forbidden_json = read_json(forbidden).await;
    assert_error_envelope(&forbidden_json, "CONTROL_OWNER_MISMATCH");

    let not_found = app
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri("/v1/tunnels/tnl_does_not_exist")
                .header("authorization", "Bearer alice-token")
                .header("idempotency-key", "contract-delete-not-found-1")
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(not_found.status(), StatusCode::NOT_FOUND);
    let not_found_json = read_json(not_found).await;
    assert_error_envelope(&not_found_json, "CONTROL_TUNNEL_NOT_FOUND");
}

fn assert_error_envelope(value: &Value, expected_code: &str) {
    assert_eq!(value["api_version"], "v1");
    assert_eq!(value["error"]["code"], expected_code);
    assert!(value["error"]["message"]
        .as_str()
        .is_some_and(|message| !message.is_empty()));
    assert!(value["error"]["help"]
        .as_str()
        .is_some_and(|help| !help.is_empty()));
}

fn is_ulid_like(value: &str) -> bool {
    value.len() == 26
        && value
            .chars()
            .all(|ch| ch.is_ascii_digit() || ('a'..='z').contains(&ch))
}

async fn read_json(response: axum::response::Response) -> Value {
    let status = response.status();
    let bytes = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("response body should be readable");
    serde_json::from_slice(&bytes).unwrap_or_else(|err| {
        panic!(
            "failed to decode JSON body for status {}: {} body={}",
            status,
            err,
            String::from_utf8_lossy(&bytes)
        )
    })
}

use axum::body::{to_bytes, Body};
use axum::http::{Method, Request, StatusCode};
use grip::control_api::{self, SeedToken};
use serde_json::{json, Value};
use std::collections::BTreeSet;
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
async fn ui_api_validate_contract_matches_v1_validate_contract() {
    let app = app();

    let v1 = app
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

    let ui = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/ui/api/tokens/validate")
                .header("authorization", "Bearer alice-token")
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");

    assert_eq!(v1.status(), StatusCode::OK);
    assert_eq!(ui.status(), StatusCode::OK);
    assert_eq!(read_json(v1).await, read_json(ui).await);
}

#[tokio::test]
async fn ui_api_tunnel_crud_contract_matches_v1_tunnel_crud_contract() {
    let app = app();

    let v1_create = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/v1/tunnels")
                .header("authorization", "Bearer alice-token")
                .header("idempotency-key", "parity-v1-create-1")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "name": "parity-v1",
                        "protocol": "http",
                        "destination_port": 3100
                    })
                    .to_string(),
                ))
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(v1_create.status(), StatusCode::CREATED);
    let v1_create_json = read_json(v1_create).await;
    assert_tunnel_contract_shape(&v1_create_json);
    let v1_tunnel_id = v1_create_json["tunnel"]["id"]
        .as_str()
        .expect("v1 tunnel id should exist")
        .to_string();

    let ui_create = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/ui/api/tunnels")
                .header("authorization", "Bearer alice-token")
                .header("idempotency-key", "parity-ui-create-1")
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({
                        "name": "parity-ui",
                        "protocol": "tcp",
                        "destination_port": 3200
                    })
                    .to_string(),
                ))
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(ui_create.status(), StatusCode::CREATED);
    let ui_create_json = read_json(ui_create).await;
    assert_tunnel_contract_shape(&ui_create_json);
    let ui_tunnel_id = ui_create_json["tunnel"]["id"]
        .as_str()
        .expect("ui tunnel id should exist")
        .to_string();

    let v1_list = app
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
    assert_eq!(v1_list.status(), StatusCode::OK);
    let v1_list_json = read_json(v1_list).await;
    assert_list_contract_shape(&v1_list_json);

    let ui_list = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/ui/api/tunnels")
                .header("authorization", "Bearer alice-token")
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(ui_list.status(), StatusCode::OK);
    let ui_list_json = read_json(ui_list).await;
    assert_list_contract_shape(&ui_list_json);

    let v1_ids = tunnel_ids(&v1_list_json);
    let ui_ids = tunnel_ids(&ui_list_json);
    assert_eq!(v1_ids, ui_ids);
    assert!(v1_ids.contains(&v1_tunnel_id));
    assert!(v1_ids.contains(&ui_tunnel_id));

    let ui_delete = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri(format!("/ui/api/tunnels/{v1_tunnel_id}"))
                .header("authorization", "Bearer alice-token")
                .header("idempotency-key", "parity-ui-delete-1")
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(ui_delete.status(), StatusCode::NO_CONTENT);

    let v1_delete = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri(format!("/v1/tunnels/{ui_tunnel_id}"))
                .header("authorization", "Bearer alice-token")
                .header("idempotency-key", "parity-v1-delete-1")
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(v1_delete.status(), StatusCode::NO_CONTENT);

    let v1_final = app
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
    let ui_final = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/ui/api/tunnels")
                .header("authorization", "Bearer alice-token")
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");

    assert_eq!(v1_final.status(), StatusCode::OK);
    assert_eq!(ui_final.status(), StatusCode::OK);
    let v1_final_json = read_json(v1_final).await;
    let ui_final_json = read_json(ui_final).await;
    assert_eq!(tunnel_ids(&v1_final_json), tunnel_ids(&ui_final_json));
}

#[tokio::test]
async fn ui_api_error_envelope_contract_matches_v1_error_contract() {
    let app = app();

    let v1_missing = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/v1/tunnels")
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    let ui_missing = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/ui/api/tunnels")
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(v1_missing.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(ui_missing.status(), StatusCode::UNAUTHORIZED);
    let v1_missing_json = read_json(v1_missing).await;
    let ui_missing_json = read_json(ui_missing).await;
    assert_eq!(v1_missing_json["error"]["code"], "CONTROL_TOKEN_MISSING");
    assert_eq!(ui_missing_json["error"]["code"], "CONTROL_TOKEN_MISSING");

    let invalid_payload = json!({
        "name": "invalid-port",
        "protocol": "http",
        "destination_port": 0
    })
    .to_string();
    let v1_invalid = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/v1/tunnels")
                .header("authorization", "Bearer alice-token")
                .header("idempotency-key", "parity-invalid-v1-1")
                .header("content-type", "application/json")
                .body(Body::from(invalid_payload.clone()))
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    let ui_invalid = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/ui/api/tunnels")
                .header("authorization", "Bearer alice-token")
                .header("idempotency-key", "parity-invalid-ui-1")
                .header("content-type", "application/json")
                .body(Body::from(invalid_payload))
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");

    assert_eq!(v1_invalid.status(), StatusCode::BAD_REQUEST);
    assert_eq!(ui_invalid.status(), StatusCode::BAD_REQUEST);
    let v1_invalid_json = read_json(v1_invalid).await;
    let ui_invalid_json = read_json(ui_invalid).await;
    assert_eq!(v1_invalid_json["api_version"], "v1");
    assert_eq!(ui_invalid_json["api_version"], "v1");
    assert_eq!(v1_invalid_json["error"]["code"], "CONTROL_INVALID_REQUEST");
    assert_eq!(ui_invalid_json["error"]["code"], "CONTROL_INVALID_REQUEST");
    assert!(v1_invalid_json["error"]["message"]
        .as_str()
        .is_some_and(|value| !value.is_empty()));
    assert!(ui_invalid_json["error"]["message"]
        .as_str()
        .is_some_and(|value| !value.is_empty()));
    assert!(v1_invalid_json["error"]["help"]
        .as_str()
        .is_some_and(|value| !value.is_empty()));
    assert!(ui_invalid_json["error"]["help"]
        .as_str()
        .is_some_and(|value| !value.is_empty()));
}

fn assert_tunnel_contract_shape(payload: &Value) {
    assert_eq!(payload["api_version"], "v1");
    assert!(payload["tunnel"]["id"]
        .as_str()
        .is_some_and(|value| !value.is_empty()));
    assert!(payload["tunnel"]["owner_id"]
        .as_str()
        .is_some_and(|value| !value.is_empty()));
    assert!(payload["tunnel"]["name"]
        .as_str()
        .is_some_and(|value| !value.is_empty()));
    assert!(matches!(
        payload["tunnel"]["protocol"].as_str(),
        Some("http") | Some("tcp")
    ));
    assert!(payload["tunnel"]["destination_port"].as_u64().is_some());
}

fn assert_list_contract_shape(payload: &Value) {
    assert_eq!(payload["api_version"], "v1");
    assert!(
        payload["tunnels"].is_array(),
        "tunnels field should be an array"
    );
}

fn tunnel_ids(payload: &Value) -> BTreeSet<String> {
    payload["tunnels"]
        .as_array()
        .expect("tunnels should be an array")
        .iter()
        .filter_map(|entry| entry["id"].as_str())
        .map(ToOwned::to_owned)
        .collect()
}

async fn read_json(response: axum::response::Response) -> Value {
    let status = response.status();
    let body = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("response body should be readable");
    serde_json::from_slice(&body).unwrap_or_else(|error| {
        panic!(
            "failed to decode JSON for status {}: {} body={}",
            status,
            error,
            String::from_utf8_lossy(&body)
        )
    })
}

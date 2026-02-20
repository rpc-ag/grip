use axum::body::{to_bytes, Body};
use axum::http::{Method, Request, StatusCode};
use grip::control_api::{self, SeedToken};
use serde_json::{json, Value};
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
async fn ui_api_validate_token_matches_control_api_contract() {
    let response = app()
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

    assert_eq!(response.status(), StatusCode::OK);
    let payload = read_json(response).await;
    assert_eq!(payload["api_version"], "v1");
    assert_eq!(payload["valid"], true);
    assert_eq!(payload["owner_id"], "alice");
}

#[tokio::test]
async fn ui_api_session_auth_can_list_create_and_delete_without_bearer_header() {
    let app = app();

    let login = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/ui/api/session/login")
                .header("authorization", "Bearer alice-token")
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(login.status(), StatusCode::OK);
    let session_cookie = login
        .headers()
        .get("set-cookie")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next())
        .expect("session cookie should be set")
        .to_string();
    let login_payload = read_json(login).await;
    let csrf_token = login_payload["csrf_token"]
        .as_str()
        .expect("csrf token should be present")
        .to_string();

    let create = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/ui/api/tunnels")
                .header("content-type", "application/json")
                .header("cookie", &session_cookie)
                .header("x-grip-csrf-token", &csrf_token)
                .header("idempotency-key", "ui-session-create-1")
                .body(Body::from(
                    json!({
                        "name": "session-created",
                        "protocol": "http",
                        "destination_port": 3002
                    })
                    .to_string(),
                ))
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(create.status(), StatusCode::CREATED);
    let create_payload = read_json(create).await;
    let tunnel_id = create_payload["tunnel"]["id"]
        .as_str()
        .expect("created tunnel id should exist")
        .to_string();

    let list = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/ui/api/tunnels")
                .header("cookie", &session_cookie)
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(list.status(), StatusCode::OK);
    let list_payload = read_json(list).await;
    assert_eq!(list_payload["tunnels"][0]["id"], tunnel_id);

    let validate = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/ui/api/tokens/validate")
                .header("cookie", &session_cookie)
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(validate.status(), StatusCode::OK);
    let validate_payload = read_json(validate).await;
    assert_eq!(validate_payload["owner_id"], "alice");

    let delete = app
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri(format!("/ui/api/tunnels/{tunnel_id}"))
                .header("cookie", &session_cookie)
                .header("x-grip-csrf-token", &csrf_token)
                .header("idempotency-key", "ui-session-delete-1")
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(delete.status(), StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn ui_api_tunnel_lifecycle_create_list_delete() {
    let app = app();

    let create = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/ui/api/tunnels")
                .header("content-type", "application/json")
                .header("authorization", "Bearer alice-token")
                .header("idempotency-key", "ui-api-create-1")
                .body(Body::from(
                    json!({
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
    let create_payload = read_json(create).await;
    let tunnel_id = create_payload["tunnel"]["id"]
        .as_str()
        .expect("created tunnel id should exist")
        .to_string();

    let list = app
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
    assert_eq!(list.status(), StatusCode::OK);
    let list_payload = read_json(list).await;
    assert_eq!(list_payload["api_version"], "v1");
    assert_eq!(list_payload["tunnels"][0]["id"], tunnel_id);

    let delete = app
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri(format!("/ui/api/tunnels/{tunnel_id}"))
                .header("authorization", "Bearer alice-token")
                .header("idempotency-key", "ui-api-delete-1")
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(delete.status(), StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn ui_api_cookie_mutation_without_csrf_is_rejected() {
    let app = app();

    let login = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/ui/api/session/login")
                .header("authorization", "Bearer alice-token")
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(login.status(), StatusCode::OK);
    let session_cookie = login
        .headers()
        .get("set-cookie")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next())
        .expect("session cookie should be set")
        .to_string();

    let create = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/ui/api/tunnels")
                .header("content-type", "application/json")
                .header("cookie", &session_cookie)
                .header("idempotency-key", "ui-csrf-missing-1")
                .body(Body::from(
                    json!({
                        "name": "csrf-missing",
                        "protocol": "http",
                        "destination_port": 3333
                    })
                    .to_string(),
                ))
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");

    assert_eq!(create.status(), StatusCode::FORBIDDEN);
    let payload = read_json(create).await;
    assert_error_envelope(&payload, "CONTROL_CSRF_TOKEN_MISSING");
}

#[tokio::test]
async fn ui_api_cookie_mutation_with_invalid_csrf_is_rejected() {
    let app = app();

    let login = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/ui/api/session/login")
                .header("authorization", "Bearer alice-token")
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(login.status(), StatusCode::OK);
    let session_cookie = login
        .headers()
        .get("set-cookie")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next())
        .expect("session cookie should be set")
        .to_string();

    let create = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/ui/api/tunnels")
                .header("content-type", "application/json")
                .header("cookie", &session_cookie)
                .header("x-grip-csrf-token", "invalid-csrf-token")
                .header("idempotency-key", "ui-csrf-invalid-1")
                .body(Body::from(
                    json!({
                        "name": "csrf-invalid",
                        "protocol": "http",
                        "destination_port": 3334
                    })
                    .to_string(),
                ))
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");

    assert_eq!(create.status(), StatusCode::FORBIDDEN);
    let payload = read_json(create).await;
    assert_error_envelope(&payload, "CONTROL_CSRF_TOKEN_INVALID");
}

#[tokio::test]
async fn ui_api_mutating_routes_generate_idempotency_key_when_missing() {
    let app = app();

    let create = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/ui/api/tunnels")
                .header("content-type", "application/json")
                .header("authorization", "Bearer alice-token")
                .body(Body::from(
                    json!({
                        "name": "api-generated-idempotency",
                        "protocol": "http",
                        "destination_port": 3001
                    })
                    .to_string(),
                ))
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");

    assert_eq!(create.status(), StatusCode::CREATED);
    let create_payload = read_json(create).await;
    let tunnel_id = create_payload["tunnel"]["id"]
        .as_str()
        .expect("created tunnel id should exist")
        .to_string();

    let delete = app
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri(format!("/ui/api/tunnels/{tunnel_id}"))
                .header("authorization", "Bearer alice-token")
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(delete.status(), StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn ui_api_create_returns_conflict_for_same_idempotency_key_with_different_payload() {
    let app = app();

    let first = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/ui/api/tunnels")
                .header("content-type", "application/json")
                .header("authorization", "Bearer alice-token")
                .header("idempotency-key", "ui-idem-conflict-1")
                .body(Body::from(
                    json!({
                        "name": "idem-conflict-a",
                        "protocol": "http",
                        "destination_port": 3005
                    })
                    .to_string(),
                ))
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(first.status(), StatusCode::CREATED);

    let conflict = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/ui/api/tunnels")
                .header("content-type", "application/json")
                .header("authorization", "Bearer alice-token")
                .header("idempotency-key", "ui-idem-conflict-1")
                .body(Body::from(
                    json!({
                        "name": "idem-conflict-b",
                        "protocol": "http",
                        "destination_port": 3006
                    })
                    .to_string(),
                ))
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");

    assert_eq!(conflict.status(), StatusCode::CONFLICT);
    let conflict_json = read_json(conflict).await;
    assert_error_envelope(&conflict_json, "CONTROL_IDEMPOTENCY_PAYLOAD_CONFLICT");
}

#[tokio::test]
async fn unknown_ui_api_route_returns_not_found() {
    let response = app()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/ui/api/does-not-exist")
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");

    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    let body = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("response body should be readable");
    assert_eq!(body, "ui api route not found");
}

#[tokio::test]
async fn ui_api_errors_preserve_control_envelope_fields() {
    let app = app();

    let missing_token = app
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
    assert_eq!(missing_token.status(), StatusCode::UNAUTHORIZED);
    let missing_token_json = read_json(missing_token).await;
    assert_error_envelope(&missing_token_json, "CONTROL_TOKEN_MISSING");

    let invalid_request = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/ui/api/tunnels")
                .header("content-type", "application/json")
                .header("authorization", "Bearer alice-token")
                .body(Body::from(
                    json!({
                        "name": "invalid-port",
                        "protocol": "http",
                        "destination_port": 0
                    })
                    .to_string(),
                ))
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(invalid_request.status(), StatusCode::BAD_REQUEST);
    let invalid_request_json = read_json(invalid_request).await;
    assert_error_envelope(&invalid_request_json, "CONTROL_INVALID_REQUEST");

    let create = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/ui/api/tunnels")
                .header("content-type", "application/json")
                .header("authorization", "Bearer alice-token")
                .body(Body::from(
                    json!({
                        "name": "owner-mismatch",
                        "protocol": "tcp",
                        "destination_port": 5432
                    })
                    .to_string(),
                ))
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(create.status(), StatusCode::CREATED);
    let create_json = read_json(create).await;
    let tunnel_id = create_json["tunnel"]["id"]
        .as_str()
        .expect("tunnel id should exist")
        .to_string();

    let owner_mismatch = app
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri(format!("/ui/api/tunnels/{tunnel_id}"))
                .header("authorization", "Bearer bob-token")
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(owner_mismatch.status(), StatusCode::FORBIDDEN);
    let owner_mismatch_json = read_json(owner_mismatch).await;
    assert_error_envelope(&owner_mismatch_json, "CONTROL_OWNER_MISMATCH");
}

fn assert_error_envelope(payload: &Value, expected_code: &str) {
    assert_eq!(payload["api_version"], "v1");
    assert_eq!(payload["error"]["code"], expected_code);
    assert!(payload["error"]["message"]
        .as_str()
        .is_some_and(|value| !value.is_empty()));
    assert!(payload["error"]["help"]
        .as_str()
        .is_some_and(|value| !value.is_empty()));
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

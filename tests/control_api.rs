use axum::body::{to_bytes, Body};
use axum::http::{Method, Request, StatusCode};
use grip::control_api::{self, SeedToken, SeedTokenRecord};
use grip::endpoint_policy::EndpointAuditAction;
use serde_json::json;
use tower::ServiceExt;

fn app() -> (axum::Router, control_api::ControlApiState) {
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
    (control_api::router(state.clone()), state)
}

fn app_with_token_records(records: Vec<SeedTokenRecord>) -> axum::Router {
    let state = control_api::ControlApiState::with_seed_token_records(records);
    control_api::router(state)
}

#[tokio::test]
async fn create_list_and_delete_tunnel_for_owner() {
    let (app, _state) = app();

    let create = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/v1/tunnels")
                .header("content-type", "application/json")
                .header("authorization", "Bearer alice-token")
                .header("idempotency-key", "create-frontend-1")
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
    let created = read_json(create).await;
    assert_eq!(created["api_version"], "v1");
    assert_eq!(created["tunnel"]["owner_id"], "alice");
    let tunnel_id = created["tunnel"]["id"]
        .as_str()
        .expect("id should be present")
        .to_string();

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
    let listed = read_json(list).await;
    let tunnels = listed["tunnels"]
        .as_array()
        .expect("tunnels should be an array");
    assert_eq!(tunnels.len(), 1);
    assert_eq!(
        tunnels[0]["id"].as_str().expect("id should be present"),
        tunnel_id
    );

    let delete = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri(format!("/v1/tunnels/{}", tunnel_id))
                .header("authorization", "Bearer alice-token")
                .header("idempotency-key", "delete-frontend-1")
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(delete.status(), StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn delete_rejects_owner_mismatch_with_stable_error_code() {
    let (app, state) = app();

    let create = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/v1/tunnels")
                .header("content-type", "application/json")
                .header("authorization", "Bearer alice-token")
                .header("idempotency-key", "create-db-1")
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
    let created = read_json(create).await;
    let tunnel_id = created["tunnel"]["id"]
        .as_str()
        .expect("id should be present")
        .to_string();

    let delete = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri(format!("/v1/tunnels/{}", tunnel_id))
                .header("authorization", "Bearer bob-token")
                .header("idempotency-key", "delete-db-owner-mismatch-1")
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(delete.status(), StatusCode::FORBIDDEN);
    let error = read_json(delete).await;
    assert_eq!(error["error"]["code"], "CONTROL_OWNER_MISMATCH");

    let audits = state
        .audit_events()
        .expect("audit events should be readable");
    assert_eq!(audits.len(), 1);
    assert_eq!(audits[0].action, EndpointAuditAction::Delete);
    assert_eq!(audits[0].actor_owner_id, "bob");
    assert_eq!(audits[0].resource_owner_id, "alice");
    assert_eq!(audits[0].reason, "ownership_mismatch");
}

#[tokio::test]
async fn token_validation_endpoint_checks_bearer_token() {
    let (app, _state) = app();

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
    let valid = read_json(ok).await;
    assert_eq!(valid["valid"], true);
    assert_eq!(valid["owner_id"], "alice");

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
    let error = read_json(missing).await;
    assert_eq!(error["error"]["code"], "CONTROL_TOKEN_MISSING");
}

#[tokio::test]
async fn invalid_token_is_rejected_for_validate_and_create() {
    let app = app_with_token_records(vec![SeedTokenRecord::active("alice", "alice-active-token")]);

    let validate = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/v1/tokens/validate")
                .header("authorization", "Bearer unknown-token")
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(validate.status(), StatusCode::UNAUTHORIZED);
    let validate_error = read_json(validate).await;
    assert_eq!(validate_error["error"]["code"], "CONTROL_TOKEN_INVALID");

    let create = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/v1/tunnels")
                .header("content-type", "application/json")
                .header("authorization", "Bearer unknown-token")
                .header("idempotency-key", "create-unknown-token-1")
                .body(Body::from(
                    json!({
                        "name": "api",
                        "protocol": "http",
                        "destination_port": 3000
                    })
                    .to_string(),
                ))
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(create.status(), StatusCode::UNAUTHORIZED);
    let create_error = read_json(create).await;
    assert_eq!(create_error["error"]["code"], "CONTROL_TOKEN_INVALID");
}

#[tokio::test]
async fn revoked_token_is_rejected_for_validate_and_create() {
    let app = app_with_token_records(vec![SeedTokenRecord::revoked(
        "alice",
        "alice-revoked-token",
    )]);

    let validate = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/v1/tokens/validate")
                .header("authorization", "Bearer alice-revoked-token")
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(validate.status(), StatusCode::UNAUTHORIZED);
    let validate_error = read_json(validate).await;
    assert_eq!(validate_error["error"]["code"], "CONTROL_TOKEN_REVOKED");

    let create = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/v1/tunnels")
                .header("content-type", "application/json")
                .header("authorization", "Bearer alice-revoked-token")
                .header("idempotency-key", "create-revoked-token-1")
                .body(Body::from(
                    json!({
                        "name": "api",
                        "protocol": "http",
                        "destination_port": 3000
                    })
                    .to_string(),
                ))
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(create.status(), StatusCode::UNAUTHORIZED);
    let create_error = read_json(create).await;
    assert_eq!(create_error["error"]["code"], "CONTROL_TOKEN_REVOKED");
}

#[tokio::test]
async fn expired_token_is_rejected_for_validate_and_create() {
    let app = app_with_token_records(vec![SeedTokenRecord::expired(
        "alice",
        "alice-expired-token",
    )]);

    let validate = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/v1/tokens/validate")
                .header("authorization", "Bearer alice-expired-token")
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(validate.status(), StatusCode::UNAUTHORIZED);
    let validate_error = read_json(validate).await;
    assert_eq!(validate_error["error"]["code"], "CONTROL_TOKEN_EXPIRED");

    let create = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/v1/tunnels")
                .header("content-type", "application/json")
                .header("authorization", "Bearer alice-expired-token")
                .header("idempotency-key", "create-expired-token-1")
                .body(Body::from(
                    json!({
                        "name": "api",
                        "protocol": "http",
                        "destination_port": 3000
                    })
                    .to_string(),
                ))
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(create.status(), StatusCode::UNAUTHORIZED);
    let create_error = read_json(create).await;
    assert_eq!(create_error["error"]["code"], "CONTROL_TOKEN_EXPIRED");
}

#[tokio::test]
async fn create_canonicalizes_endpoint_name_to_lowercase() {
    let (app, _state) = app();

    let create = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/v1/tunnels")
                .header("content-type", "application/json")
                .header("authorization", "Bearer alice-token")
                .header("idempotency-key", "create-canonicalize-1")
                .body(Body::from(
                    json!({
                        "name": "My-App",
                        "protocol": "http",
                        "destination_port": 8080
                    })
                    .to_string(),
                ))
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");

    assert_eq!(create.status(), StatusCode::CREATED);
    let created = read_json(create).await;
    assert_eq!(created["tunnel"]["name"], "my-app");
}

#[tokio::test]
async fn create_conflict_returns_409_and_audits_ownership_mismatch() {
    let (app, state) = app();

    let create_alice = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/v1/tunnels")
                .header("content-type", "application/json")
                .header("authorization", "Bearer alice-token")
                .header("idempotency-key", "create-shared-app-alice-1")
                .body(Body::from(
                    json!({
                        "name": "shared-app",
                        "protocol": "http",
                        "destination_port": 3000
                    })
                    .to_string(),
                ))
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(create_alice.status(), StatusCode::CREATED);

    let create_bob = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/v1/tunnels")
                .header("content-type", "application/json")
                .header("authorization", "Bearer bob-token")
                .header("idempotency-key", "create-shared-app-bob-1")
                .body(Body::from(
                    json!({
                        "name": "SHARED-APP",
                        "protocol": "http",
                        "destination_port": 4000
                    })
                    .to_string(),
                ))
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(create_bob.status(), StatusCode::CONFLICT);
    let error = read_json(create_bob).await;
    assert_eq!(error["error"]["code"], "CONTROL_ENDPOINT_NAME_CONFLICT");

    let audits = state
        .audit_events()
        .expect("audit events should be readable");
    assert_eq!(audits.len(), 1);
    assert_eq!(audits[0].action, EndpointAuditAction::Create);
    assert_eq!(audits[0].actor_owner_id, "bob");
    assert_eq!(audits[0].resource_owner_id, "alice");
    assert_eq!(audits[0].endpoint_name, "shared-app");
    assert_eq!(audits[0].reason, "ownership_mismatch");
}

#[tokio::test]
async fn create_with_same_requested_tunnel_id_rebinds_instead_of_name_conflict() {
    let (app, _state) = app();
    let requested_tunnel_id = "01khnpran6zpj1egmvdcmc8pk3";

    let create_first = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/v1/tunnels")
                .header("content-type", "application/json")
                .header("authorization", "Bearer alice-token")
                .header("idempotency-key", "create-http-3000-first")
                .body(Body::from(
                    json!({
                        "tunnel_id": requested_tunnel_id,
                        "name": "http-3000",
                        "protocol": "http",
                        "destination_port": 3000
                    })
                    .to_string(),
                ))
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(create_first.status(), StatusCode::CREATED);

    let create_second = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/v1/tunnels")
                .header("content-type", "application/json")
                .header("authorization", "Bearer alice-token")
                .header("idempotency-key", "create-http-3000-second")
                .body(Body::from(
                    json!({
                        "tunnel_id": requested_tunnel_id,
                        "name": "http-3000",
                        "protocol": "http",
                        "destination_port": 55010
                    })
                    .to_string(),
                ))
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(create_second.status(), StatusCode::OK);
    let rebound = read_json(create_second).await;
    assert_eq!(rebound["tunnel"]["id"], requested_tunnel_id);
    assert_eq!(rebound["tunnel"]["name"], "http-3000");
    assert_eq!(rebound["tunnel"]["destination_port"], 55010);
}

#[tokio::test]
async fn create_rejects_invalid_endpoint_name() {
    let (app, _state) = app();

    let create = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/v1/tunnels")
                .header("content-type", "application/json")
                .header("authorization", "Bearer alice-token")
                .header("idempotency-key", "create-invalid-name-1")
                .body(Body::from(
                    json!({
                        "name": "invalid name",
                        "protocol": "http",
                        "destination_port": 8080
                    })
                    .to_string(),
                ))
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");

    assert_eq!(create.status(), StatusCode::BAD_REQUEST);
    let error = read_json(create).await;
    assert_eq!(error["error"]["code"], "CONTROL_ENDPOINT_NAME_INVALID");
}

#[tokio::test]
async fn mutating_requests_require_idempotency_key() {
    let (app, _state) = app();

    let create_missing = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/v1/tunnels")
                .header("content-type", "application/json")
                .header("authorization", "Bearer alice-token")
                .body(Body::from(
                    json!({
                        "name": "missing-idem-create",
                        "protocol": "http",
                        "destination_port": 3000
                    })
                    .to_string(),
                ))
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(create_missing.status(), StatusCode::BAD_REQUEST);
    let create_error = read_json(create_missing).await;
    assert_eq!(
        create_error["error"]["code"],
        "CONTROL_IDEMPOTENCY_KEY_MISSING"
    );

    let delete_missing = app
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri("/v1/tunnels/tnl_does_not_exist")
                .header("authorization", "Bearer alice-token")
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(delete_missing.status(), StatusCode::BAD_REQUEST);
    let delete_error = read_json(delete_missing).await;
    assert_eq!(
        delete_error["error"]["code"],
        "CONTROL_IDEMPOTENCY_KEY_MISSING"
    );
}

#[tokio::test]
async fn create_replays_result_for_same_idempotency_key_and_payload() {
    let (app, _state) = app();

    let first = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/v1/tunnels")
                .header("content-type", "application/json")
                .header("authorization", "Bearer alice-token")
                .header("idempotency-key", "idem-replay-create-1")
                .body(Body::from(
                    json!({
                        "name": "idem-replay",
                        "protocol": "http",
                        "destination_port": 3000
                    })
                    .to_string(),
                ))
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(first.status(), StatusCode::CREATED);
    let first_json = read_json(first).await;
    let first_tunnel_id = first_json["tunnel"]["id"]
        .as_str()
        .expect("created tunnel id should be present")
        .to_string();

    let replay = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/v1/tunnels")
                .header("content-type", "application/json")
                .header("authorization", "Bearer alice-token")
                .header("idempotency-key", "idem-replay-create-1")
                .body(Body::from(
                    json!({
                        "name": "IDEM-REPLAY",
                        "protocol": "http",
                        "destination_port": 3000
                    })
                    .to_string(),
                ))
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(replay.status(), StatusCode::CREATED);
    let replay_json = read_json(replay).await;
    let replay_tunnel_id = replay_json["tunnel"]["id"]
        .as_str()
        .expect("replayed tunnel id should be present")
        .to_string();
    assert_eq!(replay_tunnel_id, first_tunnel_id);

    let list = app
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
    let listed = read_json(list).await;
    assert_eq!(
        listed["tunnels"]
            .as_array()
            .expect("tunnels must be an array")
            .len(),
        1
    );
}

#[tokio::test]
async fn create_rejects_same_idempotency_key_with_different_payload() {
    let (app, _state) = app();

    let first = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/v1/tunnels")
                .header("content-type", "application/json")
                .header("authorization", "Bearer alice-token")
                .header("idempotency-key", "idem-conflict-create-1")
                .body(Body::from(
                    json!({
                        "name": "idem-conflict",
                        "protocol": "http",
                        "destination_port": 3000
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
                .uri("/v1/tunnels")
                .header("content-type", "application/json")
                .header("authorization", "Bearer alice-token")
                .header("idempotency-key", "idem-conflict-create-1")
                .body(Body::from(
                    json!({
                        "name": "idem-conflict",
                        "protocol": "http",
                        "destination_port": 4000
                    })
                    .to_string(),
                ))
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(conflict.status(), StatusCode::CONFLICT);
    let conflict_json = read_json(conflict).await;
    assert_eq!(
        conflict_json["error"]["code"],
        "CONTROL_IDEMPOTENCY_PAYLOAD_CONFLICT"
    );
}

async fn read_json(response: axum::response::Response) -> serde_json::Value {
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

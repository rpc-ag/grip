use axum::body::{to_bytes, Body};
use axum::http::{Method, Request, StatusCode};
use grip::control_api::{self, SeedToken};
use tower::ServiceExt;

#[tokio::test]
async fn ssh_share_creation_is_idempotent_and_browser_join_uses_http_only_cookie() {
    let app = control_api::router(control_api::ControlApiState::with_seed_tokens_and_routing(
        [SeedToken {
            owner_id: "ssh-owner".to_string(),
            token: "ssh-owner-token".to_string(),
        }],
        "127.0.0.1",
        "grip.local",
    ));
    let create_body = r#"{"ttl_secs":3600,"require_approval":false,"read_only":false}"#;

    let created = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/v1/ssh-shares")
                .header("host", "grip.local")
                .header("authorization", "Bearer ssh-owner-token")
                .header("idempotency-key", "ssh-create-1")
                .header("content-type", "application/json")
                .body(Body::from(create_body))
                .expect("share create request should be valid"),
        )
        .await
        .expect("share create should complete");
    assert_eq!(created.status(), StatusCode::CREATED);
    let payload = read_json(created).await;
    let share_id = payload["share_id"]
        .as_str()
        .expect("share id should be present")
        .to_string();
    let join_token = payload["join_token"]
        .as_str()
        .expect("one-time join token should be present")
        .to_string();
    assert!(payload["agent_token"].as_str().is_some());

    let replayed = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/v1/ssh-shares")
                .header("host", "grip.local")
                .header("authorization", "Bearer ssh-owner-token")
                .header("idempotency-key", "ssh-create-1")
                .header("content-type", "application/json")
                .body(Body::from(create_body))
                .expect("share replay request should be valid"),
        )
        .await
        .expect("share replay should complete");
    assert_eq!(replayed.status(), StatusCode::CREATED);
    assert_eq!(read_json(replayed).await["share_id"], share_id);

    let listed = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/v1/ssh-shares")
                .header("authorization", "Bearer ssh-owner-token")
                .body(Body::empty())
                .expect("share list request should be valid"),
        )
        .await
        .expect("share list should complete");
    assert_eq!(listed.status(), StatusCode::OK);
    let listed_payload = read_json(listed).await;
    assert_eq!(listed_payload["shares"][0]["share_id"], share_id);
    assert_eq!(listed_payload["shares"][0]["agent_connected"], false);

    let share_host = format!("{share_id}.grip.local");
    let join = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/v1/ssh-shares/{share_id}/join"))
                // Model Caddy's h2c upstream authority rewrite: the Host seen
                // by the edge is its local upstream, while this internal
                // header carries the browser's original share hostname.
                .header("host", "127.0.0.1:8787")
                .header("x-grip-original-host", &share_host)
                .header("origin", format!("http://{share_host}"))
                .header("content-type", "application/json")
                .body(Body::from(format!(r#"{{"join_token":"{join_token}"}}"#)))
                .expect("join request should be valid"),
        )
        .await
        .expect("join request should complete");
    assert_eq!(join.status(), StatusCode::OK);
    let set_cookie = join
        .headers()
        .get("set-cookie")
        .and_then(|value| value.to_str().ok())
        .expect("join should set a participant cookie")
        .to_string();
    assert!(set_cookie.contains("HttpOnly"));
    assert!(set_cookie.contains("SameSite=Strict"));
    let cookie_pair = set_cookie
        .split(';')
        .next()
        .expect("cookie pair should exist")
        .to_string();
    let join_payload = read_json(join).await;
    let participant_id = join_payload["participant_id"]
        .as_str()
        .expect("participant id should be returned")
        .to_string();

    let sessions = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/v1/ssh-shares")
                .header("authorization", "Bearer ssh-owner-token")
                .body(Body::empty())
                .expect("share list request should be valid"),
        )
        .await
        .expect("session list should complete");
    let sessions = read_json(sessions).await;
    assert_eq!(
        sessions["shares"][0]["participants"][0]["participant_id"],
        participant_id
    );

    let status = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/v1/ssh-shares/{share_id}/join"))
                .header("host", &share_host)
                .header("cookie", cookie_pair)
                .body(Body::empty())
                .expect("join status request should be valid"),
        )
        .await
        .expect("join status should complete");
    assert_eq!(status.status(), StatusCode::OK);
    let status_payload = read_json(status).await;
    assert_eq!(status_payload["participant_id"], participant_id);
    assert_eq!(status_payload["state"], "connected");

    let reused_join_token = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/v1/ssh-shares/{share_id}/join"))
                .header("host", "127.0.0.1:8787")
                .header("x-grip-original-host", &share_host)
                .header("origin", format!("http://{share_host}"))
                .header("content-type", "application/json")
                .body(Body::from(format!(r#"{{"join_token":"{join_token}"}}"#)))
                .expect("replayed join request should be valid"),
        )
        .await
        .expect("replayed join request should complete");
    assert_eq!(reused_join_token.status(), StatusCode::UNAUTHORIZED);

    let share_page = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/")
                .header("host", &share_host)
                .body(Body::empty())
                .expect("share page request should be valid"),
        )
        .await
        .expect("share page should complete");
    assert_eq!(share_page.status(), StatusCode::OK);
    let html = to_bytes(share_page.into_body(), usize::MAX)
        .await
        .expect("share page body should be readable");
    let html = std::str::from_utf8(&html).expect("share page should be utf8");
    assert!(html.contains(&format!("grip-ssh-share-id\" content=\"{share_id}")));
}

async fn read_json(response: axum::response::Response) -> serde_json::Value {
    let bytes = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("JSON response body should be readable");
    serde_json::from_slice(&bytes).expect("response should contain valid JSON")
}

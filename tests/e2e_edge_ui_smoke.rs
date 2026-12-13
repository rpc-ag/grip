use axum::body::{to_bytes, Body};
use axum::http::{Method, Request, StatusCode};
use grip::control_api::{self, SeedToken};
use serde_json::json;
use tower::ServiceExt;

fn app() -> axum::Router {
    let state = control_api::ControlApiState::with_seed_tokens([SeedToken {
        owner_id: "edge-ui-smoke".to_string(),
        token: "edge-ui-smoke-token".to_string(),
    }]);
    control_api::router(state)
}

#[tokio::test]
async fn edge_ui_smoke_login_create_list_copy_actions_and_delete() {
    let app = app();

    let ui_shell = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/ui")
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("ui shell request should succeed");
    assert_eq!(ui_shell.status(), StatusCode::OK);
    let ui_shell_html = read_text(ui_shell).await;
    assert!(ui_shell_html.contains("id=\"root\""));
    assert!(ui_shell_html.contains("name=\"grip-ssh-share-id\""));

    let marker = "src=\"";
    let start = ui_shell_html.find(marker).expect("script src should exist") + marker.len();
    let tail = &ui_shell_html[start..];
    let script_path = &tail[..tail.find('"').expect("script src should terminate")];
    let app_js = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(script_path)
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("ui javascript request should succeed");
    assert_eq!(app_js.status(), StatusCode::OK);
    let javascript = read_text(app_js).await;
    assert!(javascript.contains("Bearer Token"));
    assert!(javascript.contains("Public URL copied"));
    assert!(javascript.contains("delete-confirm-input"));
    assert!(javascript.contains("Grip SSH"));

    let login = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/ui/api/session/login")
                .header("authorization", "Bearer edge-ui-smoke-token")
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("ui login request should succeed");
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

    let whoami = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/ui/api/session/whoami")
                .header("cookie", &session_cookie)
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("ui whoami request should succeed");
    assert_eq!(whoami.status(), StatusCode::OK);
    let whoami_payload = read_json(whoami).await;
    assert_eq!(whoami_payload["owner_id"], "edge-ui-smoke");

    let create = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/ui/api/tunnels")
                .header("content-type", "application/json")
                .header("cookie", &session_cookie)
                .header("x-grip-csrf-token", &csrf_token)
                .header("idempotency-key", "edge-ui-e2e-create-1")
                .body(Body::from(
                    json!({
                        "name": "edge-ui-smoke-http",
                        "protocol": "http",
                        "destination_port": 3020
                    })
                    .to_string(),
                ))
                .expect("request should be valid"),
        )
        .await
        .expect("ui create request should succeed");
    assert_eq!(create.status(), StatusCode::CREATED);
    let create_payload = read_json(create).await;
    let tunnel_id = create_payload["tunnel"]["id"]
        .as_str()
        .expect("created tunnel id should be present")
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
        .expect("ui list request should succeed");
    assert_eq!(list.status(), StatusCode::OK);
    let list_payload = read_json(list).await;
    let tunnels = list_payload["tunnels"]
        .as_array()
        .expect("list tunnels should be an array");
    assert!(
        tunnels
            .iter()
            .any(|tunnel| tunnel["id"].as_str().is_some_and(|id| id == tunnel_id)),
        "created tunnel should appear in list"
    );

    let delete = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri(format!("/ui/api/tunnels/{tunnel_id}"))
                .header("cookie", &session_cookie)
                .header("x-grip-csrf-token", &csrf_token)
                .header("idempotency-key", "edge-ui-e2e-delete-1")
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("ui delete request should succeed");
    assert_eq!(delete.status(), StatusCode::NO_CONTENT);

    let final_list = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/ui/api/tunnels")
                .header("cookie", &session_cookie)
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("final ui list request should succeed");
    assert_eq!(final_list.status(), StatusCode::OK);
    let final_payload = read_json(final_list).await;
    let final_tunnels = final_payload["tunnels"]
        .as_array()
        .expect("final list tunnels should be an array");
    assert!(final_tunnels.is_empty());
}

async fn read_text(response: axum::response::Response) -> String {
    let bytes = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("response body should be readable");
    String::from_utf8(bytes.to_vec()).expect("response body should be utf8")
}

async fn read_json(response: axum::response::Response) -> serde_json::Value {
    let bytes = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("response body should be readable");
    serde_json::from_slice(&bytes).expect("response body should be valid JSON")
}

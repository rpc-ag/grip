use axum::body::{to_bytes, Body};
use axum::http::{Method, Request, StatusCode};
use grip::control_api::{self, SeedToken};
use tower::ServiceExt;

fn app() -> axum::Router {
    let state = control_api::ControlApiState::with_seed_tokens([SeedToken {
        owner_id: "alice".to_string(),
        token: "alice-token".to_string(),
    }]);
    control_api::router(state)
}

#[tokio::test]
async fn ui_index_route_serves_embedded_shell() {
    let response = app()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/ui")
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");

    assert_eq!(response.status(), StatusCode::OK);
    let content_type = response
        .headers()
        .get("content-type")
        .expect("content type should be set")
        .to_str()
        .expect("content type should be valid utf8");
    assert!(
        content_type.starts_with("text/html"),
        "unexpected content type: {content_type}"
    );

    let body = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("response body should be readable");
    let html = String::from_utf8_lossy(&body);
    assert!(html.contains("Grip Edge UI"));
    assert!(html.contains("id=\"root\""));
    assert!(html.contains("name=\"grip-ssh-share-id\""));
}

#[tokio::test]
async fn ui_root_route_serves_embedded_shell() {
    let response = app()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/")
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");

    assert_eq!(response.status(), StatusCode::OK);
    let content_type = response
        .headers()
        .get("content-type")
        .expect("content type should be set")
        .to_str()
        .expect("content type should be valid utf8");
    assert!(
        content_type.starts_with("text/html"),
        "unexpected content type: {content_type}"
    );

    let body = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("response body should be readable");
    let html = String::from_utf8_lossy(&body);
    assert!(html.contains("Grip Edge UI"));
}

#[tokio::test]
async fn ui_pages_include_clickjacking_protection_headers() {
    let response = app()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/ui")
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");

    assert_eq!(
        response
            .headers()
            .get("x-frame-options")
            .expect("x-frame-options should be set"),
        "DENY"
    );
    assert_eq!(
        response
            .headers()
            .get("content-security-policy")
            .expect("content-security-policy should be set"),
        "default-src 'self'; base-uri 'self'; frame-ancestors 'none'; object-src 'none'"
    );
}

#[tokio::test]
async fn ui_assets_route_serves_embedded_javascript() {
    let app = app();
    let index = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/ui")
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("index request should succeed");
    let index_body = to_bytes(index.into_body(), usize::MAX)
        .await
        .expect("index body should be readable");
    let html = String::from_utf8_lossy(&index_body);
    let marker = "src=\"";
    let start = html.find(marker).expect("script src should exist") + marker.len();
    let tail = &html[start..];
    let script_path = &tail[..tail.find('"').expect("script src should terminate")];
    let response = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(script_path)
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");

    assert_eq!(response.status(), StatusCode::OK);
    let content_type = response
        .headers()
        .get("content-type")
        .expect("content type should be set")
        .to_str()
        .expect("content type should be valid utf8");
    assert!(
        content_type.contains("javascript"),
        "unexpected content type: {content_type}"
    );

    let body = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("response body should be readable");
    let javascript = String::from_utf8_lossy(&body);
    assert!(javascript.contains("Bearer Token"));
    assert!(javascript.contains("Grip SSH"));
}

#[tokio::test]
async fn ui_client_routes_fallback_to_index_html() {
    let response = app()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/ui/tunnels/active")
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");

    assert_eq!(response.status(), StatusCode::OK);
    let content_type = response
        .headers()
        .get("content-type")
        .expect("content type should be set")
        .to_str()
        .expect("content type should be valid utf8");
    assert!(
        content_type.starts_with("text/html"),
        "unexpected content type: {content_type}"
    );
}

#[tokio::test]
async fn ui_missing_asset_returns_not_found() {
    let response = app()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/ui/assets/missing.js")
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");

    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

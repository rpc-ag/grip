use axum::body::{to_bytes, Body};
use axum::http::{Method, Request, StatusCode};
use grip::control_api::{self, SeedToken};
use tower::ServiceExt;

fn app_with_cors(origins: &[&str]) -> axum::Router {
    let state = control_api::ControlApiState::with_seed_tokens([SeedToken {
        owner_id: "alice".to_string(),
        token: "alice-token".to_string(),
    }])
    .with_ui_cors_allowed_origins(origins.iter().copied());
    control_api::router(state)
}

#[tokio::test]
async fn ui_api_preflight_allows_configured_origin() {
    let response = app_with_cors(&["https://ui.example.com"])
        .oneshot(
            Request::builder()
                .method(Method::OPTIONS)
                .uri("/ui/api/tunnels")
                .header("origin", "https://ui.example.com")
                .header("access-control-request-method", "POST")
                .header(
                    "access-control-request-headers",
                    "authorization,content-type",
                )
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");

    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    assert_eq!(
        response
            .headers()
            .get("access-control-allow-origin")
            .expect("allow-origin should be set"),
        "https://ui.example.com"
    );
    assert_eq!(
        response
            .headers()
            .get("access-control-allow-methods")
            .expect("allow-methods should be set"),
        "GET,POST,DELETE,OPTIONS"
    );
    assert_eq!(
        response
            .headers()
            .get("access-control-allow-headers")
            .expect("allow-headers should be set"),
        "authorization,content-type,idempotency-key,x-grip-csrf-token"
    );
}

#[tokio::test]
async fn ui_api_rejects_disallowed_origin_when_cors_is_enabled() {
    let response = app_with_cors(&["https://ui.example.com"])
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/ui/api/tokens/validate")
                .header("origin", "https://other-ui.example.com")
                .header("authorization", "Bearer alice-token")
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");

    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    let body = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("response body should be readable");
    assert_eq!(body, "origin is not allowed for ui api route");
}

#[tokio::test]
async fn ui_api_allows_request_without_cors_headers_by_default() {
    let response = app_with_cors(&[])
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/ui/api/tokens/validate")
                .header("origin", "https://ui.example.com")
                .header("authorization", "Bearer alice-token")
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");

    assert_eq!(response.status(), StatusCode::OK);
    assert!(
        response
            .headers()
            .get("access-control-allow-origin")
            .is_none(),
        "CORS should remain disabled unless allow origins are configured"
    );
}

#[tokio::test]
async fn ui_api_attaches_cors_headers_for_allowed_origin_on_normal_response() {
    let response = app_with_cors(&["https://ui.example.com"])
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/ui/api/tokens/validate")
                .header("origin", "https://ui.example.com")
                .header("authorization", "Bearer alice-token")
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response
            .headers()
            .get("access-control-allow-origin")
            .expect("allow-origin should be set"),
        "https://ui.example.com"
    );
}

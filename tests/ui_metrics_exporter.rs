use axum::body::{to_bytes, Body};
use axum::http::{Method, Request, StatusCode};
use axum::routing::get;
use grip::control_api::{self, SeedToken};
use grip::metrics::metrics_handler;
use tower::ServiceExt;

fn app() -> axum::Router {
    let state = control_api::ControlApiState::with_seed_tokens([SeedToken {
        owner_id: "alice".to_string(),
        token: "alice-token".to_string(),
    }]);
    control_api::router(state).route("/metrics", get(metrics_handler))
}

#[tokio::test]
async fn metrics_export_includes_ui_request_and_action_counters() {
    let app = app();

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

    let metrics = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/metrics")
                .body(Body::empty())
                .expect("request should be valid"),
        )
        .await
        .expect("handler should return response");
    assert_eq!(metrics.status(), StatusCode::OK);

    let body = to_bytes(metrics.into_body(), usize::MAX)
        .await
        .expect("metrics response body should be readable");
    let payload = String::from_utf8_lossy(&body);
    assert!(payload.contains("# HELP ui_requests_total"));
    assert!(payload.contains("# HELP ui_actions_total"));
    assert!(payload.contains("ui_requests_total{route=\"/ui/api/tunnels\",status=\"200\"}"));
    assert!(payload.contains("ui_actions_total{action=\"ui.tunnel.list\",status=\"200\"}"));
}

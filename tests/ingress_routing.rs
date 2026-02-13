use axum::body::to_bytes;
use axum::response::IntoResponse;
use grip::ingress::{
    IngressResolution, IngressRouter, RouteTarget, INGRESS_OFFLINE_CODE, INGRESS_OFFLINE_HELP,
};

#[test]
fn http_resolution_prefers_exact_host_path_then_wildcard_then_default() {
    let mut router = IngressRouter::default();
    router.register_http_wildcard(
        "*.shared.grip.test",
        "/",
        RouteTarget::online("tnl_wildcard", 3000),
    );
    router.register_http_exact(
        "api.shared.grip.test",
        "/v1",
        RouteTarget::online("tnl_exact", 3001),
    );
    router.set_http_default(RouteTarget::online("tnl_default", 3002));

    assert_online(
        router.resolve_http("api.shared.grip.test", "/v1/users"),
        "tnl_exact",
    );
    assert_online(
        router.resolve_http("other.shared.grip.test", "/anything"),
        "tnl_wildcard",
    );
    assert_online(router.resolve_http("plain.example.net", "/"), "tnl_default");
}

#[test]
fn http_resolution_uses_most_specific_path_for_exact_host() {
    let mut router = IngressRouter::default();
    router.register_http_exact(
        "api.shared.grip.test",
        "/",
        RouteTarget::online("tnl_root", 3000),
    );
    router.register_http_exact(
        "api.shared.grip.test",
        "/api",
        RouteTarget::online("tnl_api", 3001),
    );

    assert_online(
        router.resolve_http("api.shared.grip.test", "/api/v2"),
        "tnl_api",
    );
    assert_online(
        router.resolve_http("api.shared.grip.test", "/docs"),
        "tnl_root",
    );
}

#[test]
fn tcp_resolution_uses_exact_port_match() {
    let mut router = IngressRouter::default();
    router.register_tcp(443, RouteTarget::online("tnl_https", 8443));

    assert_online(router.resolve_tcp(443), "tnl_https");
    assert!(matches!(
        router.resolve_tcp(444),
        IngressResolution::NotFound
    ));
}

#[tokio::test]
async fn offline_tunnel_resolution_returns_stable_unavailable_response() {
    let mut router = IngressRouter::default();
    router.register_http_exact(
        "api.shared.grip.test",
        "/",
        RouteTarget::offline("tnl_offline", 3000, "agent disconnected"),
    );

    let offline = match router.resolve_http("api.shared.grip.test", "/") {
        IngressResolution::Offline(offline) => offline,
        other => panic!("expected offline resolution, got {other:?}"),
    };

    let response = offline.into_response();
    assert_eq!(
        response.status(),
        axum::http::StatusCode::SERVICE_UNAVAILABLE
    );
    let body = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body should be readable");
    let json: serde_json::Value =
        serde_json::from_slice(&body).expect("response body should be valid JSON");

    assert_eq!(json["api_version"], "v1");
    assert_eq!(json["error"]["code"], INGRESS_OFFLINE_CODE);
    assert_eq!(json["error"]["help"], INGRESS_OFFLINE_HELP);
    assert!(json["error"]["message"]
        .as_str()
        .expect("message should be string")
        .contains("tnl_offline"));
}

fn assert_online(resolution: IngressResolution, expected_tunnel_id: &str) {
    match resolution {
        IngressResolution::Online(target) => assert_eq!(target.tunnel_id, expected_tunnel_id),
        other => panic!("expected online route for {expected_tunnel_id}, got {other:?}"),
    }
}

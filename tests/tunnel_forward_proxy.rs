use axum::body::{to_bytes, Body, Bytes};
use axum::extract::OriginalUri;
use axum::http::{header, HeaderMap, HeaderValue, Method, Request, Response, StatusCode, Version};
use axum::routing::any;
use axum::{response::IntoResponse, Router};
use futures_util::stream;
use grip::control_api::{self, SeedToken};
use http_body::Frame;
use http_body_util::{BodyExt, StreamBody};
use std::convert::Infallible;
use tower::ServiceExt;

#[tokio::test(flavor = "current_thread")]
async fn edge_tunnel_proxy_forwards_path_query_method_and_body_to_local_service() {
    let local_listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("local listener should bind");
    let local_addr = local_listener
        .local_addr()
        .expect("local listener address should resolve");

    let local_service = Router::new()
        .route("/", any(local_echo))
        .route("/*tail", any(local_echo));
    tokio::spawn(async move {
        axum::serve(local_listener, local_service)
            .await
            .expect("local echo service should run");
    });

    let edge = control_api::router(control_api::ControlApiState::with_seed_tokens([
        SeedToken {
            owner_id: "proxy-user".to_string(),
            token: "proxy-token".to_string(),
        },
    ]));

    let create = edge
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/v1/tunnels")
                .header("content-type", "application/json")
                .header("authorization", "Bearer proxy-token")
                .header("idempotency-key", "proxy-create-1")
                .body(Body::from(format!(
                    r#"{{"name":"proxy-http","protocol":"http","destination_port":{}}}"#,
                    local_addr.port()
                )))
                .expect("create request should be valid"),
        )
        .await
        .expect("create tunnel request should complete");
    assert_eq!(create.status(), StatusCode::CREATED);
    let created = read_json(create).await;
    let tunnel_id = created["tunnel"]["id"]
        .as_str()
        .expect("created tunnel id should exist")
        .to_string();

    let proxied = edge
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/tunnel/{}/hello/world?x=1&y=2", tunnel_id))
                .body(Body::from("ping-body"))
                .expect("proxied request should be valid"),
        )
        .await
        .expect("proxied request should complete");
    assert_eq!(proxied.status(), StatusCode::OK);
    let body = to_bytes(proxied.into_body(), usize::MAX)
        .await
        .expect("proxied response body should be readable");
    let body = std::str::from_utf8(&body).expect("proxied response should be utf8");
    assert!(body.contains("method=POST"));
    assert!(body.contains("path=/hello/world"));
    assert!(body.contains("query=x=1&y=2"));
    assert!(body.contains("body=ping-body"));

    let host_proxied = edge
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/from/host?mode=subdomain")
                .header("host", format!("{}.grip.local", tunnel_id))
                .body(Body::empty())
                .expect("subdomain proxied request should be valid"),
        )
        .await
        .expect("subdomain proxied request should complete");
    assert_eq!(host_proxied.status(), StatusCode::OK);
    let body = to_bytes(host_proxied.into_body(), usize::MAX)
        .await
        .expect("subdomain proxied response body should be readable");
    let body = std::str::from_utf8(&body).expect("subdomain proxied response should be utf8");
    assert!(body.contains("method=GET"));
    assert!(body.contains("path=/from/host"));
    assert!(body.contains("query=mode=subdomain"));

    let host_root_proxied = edge
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/?source=subdomain-root")
                .header("host", format!("{}.grip.local", tunnel_id))
                .body(Body::empty())
                .expect("subdomain root proxied request should be valid"),
        )
        .await
        .expect("subdomain root proxied request should complete");
    assert_eq!(host_root_proxied.status(), StatusCode::OK);
    let body = to_bytes(host_root_proxied.into_body(), usize::MAX)
        .await
        .expect("subdomain root proxied response body should be readable");
    let body = std::str::from_utf8(&body).expect("subdomain root proxied response should be utf8");
    assert!(body.contains("path=/"));
    assert!(body.contains("query=source=subdomain-root"));

    let trailing_slash = edge
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/tunnel/{}/?source=root", tunnel_id))
                .body(Body::empty())
                .expect("root forwarded request should be valid"),
        )
        .await
        .expect("root forwarded request should complete");
    assert_eq!(trailing_slash.status(), StatusCode::OK);
    let body = to_bytes(trailing_slash.into_body(), usize::MAX)
        .await
        .expect("root forwarded body should be readable");
    let body = std::str::from_utf8(&body).expect("root forwarded body should be utf8");
    assert!(body.contains("path=/"));
    assert!(body.contains("query=source=root"));
}

#[tokio::test(flavor = "current_thread")]
async fn edge_tunnel_proxy_preserves_grpc_http2_and_status_trailers() {
    let upstream_listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("gRPC upstream listener should bind");
    let upstream_port = upstream_listener
        .local_addr()
        .expect("gRPC upstream address should resolve")
        .port();
    let upstream = Router::new()
        .route("/*tail", any(grpc_echo_upstream))
        .route("/", any(grpc_echo_upstream));
    tokio::spawn(async move {
        axum::serve(upstream_listener, upstream)
            .await
            .expect("gRPC upstream should run");
    });

    let edge = control_api::router(control_api::ControlApiState::with_seed_tokens([
        SeedToken {
            owner_id: "grpc-user".to_string(),
            token: "grpc-token".to_string(),
        },
    ]));

    let create = edge
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/v1/tunnels")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::AUTHORIZATION, "Bearer grpc-token")
                .header("idempotency-key", "grpc-create-1")
                .body(Body::from(format!(
                    r#"{{"name":"grpc-http2","protocol":"http","destination_port":{upstream_port}}}"#
                )))
                .expect("gRPC tunnel create request should be valid"),
        )
        .await
        .expect("gRPC tunnel create should complete");
    assert_eq!(create.status(), StatusCode::CREATED);
    let created = read_json(create).await;
    let tunnel_id = created["tunnel"]["id"]
        .as_str()
        .expect("created gRPC tunnel id should exist")
        .to_string();

    let request_frames = stream::iter([
        Ok::<_, Infallible>(Frame::data(Bytes::from_static(&[0, 0]))),
        Ok(Frame::data(Bytes::from_static(&[0, 0, 0]))),
    ]);
    let grpc_request_body = Body::new(StreamBody::new(request_frames));
    let proxied = edge
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .version(Version::HTTP_2)
                .uri(format!("/tunnel/{tunnel_id}/demo.Greeter/SayHello"))
                .header(header::CONTENT_TYPE, "application/grpc+proto")
                .header(header::TE, "trailers")
                .body(grpc_request_body)
                .expect("gRPC call request should be valid"),
        )
        .await
        .expect("gRPC proxy request should complete");

    assert_eq!(proxied.status(), StatusCode::OK);
    assert_eq!(
        proxied.headers().get(header::CONTENT_TYPE).unwrap(),
        "application/grpc"
    );

    let mut body = proxied.into_body();
    let mut response_data = Vec::new();
    let mut response_trailers = None;
    while let Some(frame) = body.frame().await {
        let frame = frame.expect("gRPC response frame should be readable");
        if let Some(data) = frame.data_ref() {
            response_data.extend_from_slice(data);
        }
        if let Some(trailers) = frame.trailers_ref() {
            response_trailers = Some(trailers.clone());
        }
    }

    assert_eq!(response_data, [0, 0, 0, 0, 0]);
    assert_eq!(
        response_trailers
            .expect("gRPC status trailers should be preserved")
            .get("grpc-status")
            .unwrap(),
        "0"
    );
}

async fn grpc_echo_upstream(request: Request<Body>) -> Response<Body> {
    let request_version = request.version();
    let grpc_content_type = request
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(|value| value.starts_with("application/grpc"))
        .unwrap_or(false);
    let grpc_te = request
        .headers()
        .get(header::TE)
        .map(|value| value == "trailers")
        .unwrap_or(false);
    let request_body = to_bytes(request.into_body(), usize::MAX)
        .await
        .unwrap_or_default();

    if request_version != Version::HTTP_2
        || !grpc_content_type
        || !grpc_te
        || request_body.as_ref() != [0, 0, 0, 0, 0]
    {
        return StatusCode::BAD_REQUEST.into_response();
    }

    let mut trailers = HeaderMap::new();
    trailers.insert("grpc-status", HeaderValue::from_static("0"));
    let response_frames = stream::iter([
        Ok::<_, Infallible>(Frame::data(Bytes::from_static(&[0, 0, 0, 0, 0]))),
        Ok(Frame::trailers(trailers)),
    ]);
    let response_body = Body::new(StreamBody::new(response_frames));
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/grpc")
        .body(response_body)
        .expect("gRPC response should be valid")
}

async fn local_echo(
    method: Method,
    OriginalUri(uri): OriginalUri,
    body: Bytes,
) -> impl IntoResponse {
    let payload = String::from_utf8(body.to_vec()).unwrap_or_else(|_| "<binary>".to_string());
    format!(
        "method={};path={};query={};body={}",
        method,
        uri.path(),
        uri.query().unwrap_or(""),
        payload
    )
}

async fn read_json(response: axum::response::Response) -> serde_json::Value {
    let body = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("response body should be readable");
    serde_json::from_slice(&body).expect("response body should be valid JSON")
}

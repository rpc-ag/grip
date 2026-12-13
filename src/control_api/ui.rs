use axum::body::Body;
use axum::extract::Path;
use axum::http::{header, HeaderName, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use mime_guess::from_path;
use rust_embed::RustEmbed;

#[derive(RustEmbed)]
#[folder = "ui/dist/"]
struct EdgeUiAssets;

const INDEX_FILE: &str = "index.html";
const CONTENT_TYPE_HTML: &str = "text/html; charset=utf-8";
const CONTENT_TYPE_OCTET_STREAM: &str = "application/octet-stream";
const UI_FRAME_OPTIONS: &str = "DENY";
const UI_CONTENT_SECURITY_POLICY: &str =
    "default-src 'self'; base-uri 'self'; frame-ancestors 'none'; object-src 'none'";

pub(super) fn ui_adapter_ready() -> bool {
    EdgeUiAssets::get(INDEX_FILE).is_some()
}

pub(super) async fn ui_index() -> Response {
    serve_index()
}

pub(super) fn ssh_share_index(share_id: &str) -> Response {
    let Some(index) = EdgeUiAssets::get(INDEX_FILE) else {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            "ui index asset is missing from embedded bundle",
        )
            .into_response();
    };
    let html = String::from_utf8_lossy(&index.data).replace(
        "name=\"grip-ssh-share-id\" content=\"\"",
        &format!("name=\"grip-ssh-share-id\" content=\"{share_id}\""),
    );
    let mut response = Response::new(Body::from(html));
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static(CONTENT_TYPE_HTML),
    );
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    apply_ui_security_headers(&mut response);
    response
}

pub(super) async fn ui_asset_or_index(Path(path): Path<String>) -> Response {
    let normalized = path.trim_start_matches('/');
    if normalized.is_empty() {
        return serve_index();
    }

    if normalized.starts_with("api/") {
        return (StatusCode::NOT_FOUND, "ui api route not found").into_response();
    }

    if let Some(response) = serve_asset(normalized) {
        return response;
    }

    if looks_like_asset_path(normalized) {
        return (StatusCode::NOT_FOUND, "ui asset not found").into_response();
    }

    serve_index()
}

fn serve_index() -> Response {
    serve_embedded_asset(INDEX_FILE).unwrap_or_else(|| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            "ui index asset is missing from embedded bundle",
        )
            .into_response()
    })
}

fn serve_asset(path: &str) -> Option<Response> {
    serve_embedded_asset(path)
}

fn serve_embedded_asset(path: &str) -> Option<Response> {
    let embedded = EdgeUiAssets::get(path)?;
    let content_type = if path == INDEX_FILE {
        CONTENT_TYPE_HTML.to_string()
    } else {
        from_path(path)
            .first_raw()
            .unwrap_or(CONTENT_TYPE_OCTET_STREAM)
            .to_string()
    };

    let mut response = Response::new(Body::from(embedded.data.into_owned()));
    if let Ok(value) = HeaderValue::from_str(&content_type) {
        response.headers_mut().insert(header::CONTENT_TYPE, value);
    }
    apply_ui_security_headers(&mut response);

    Some(response)
}

fn looks_like_asset_path(path: &str) -> bool {
    path.starts_with("assets/")
        || path
            .rsplit('/')
            .next()
            .map(|segment| segment.contains('.'))
            .unwrap_or(false)
}

fn apply_ui_security_headers(response: &mut Response) {
    response.headers_mut().insert(
        HeaderName::from_static("x-frame-options"),
        HeaderValue::from_static(UI_FRAME_OPTIONS),
    );
    response.headers_mut().insert(
        HeaderName::from_static("content-security-policy"),
        HeaderValue::from_static(UI_CONTENT_SECURITY_POLICY),
    );
    response.headers_mut().insert(
        HeaderName::from_static("referrer-policy"),
        HeaderValue::from_static("no-referrer"),
    );
}

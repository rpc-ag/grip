use axum::body::Body;
use hyper::header::{self, HeaderMap, HeaderName, HeaderValue};
use hyper::{Method, Request, Response, Uri, Version};
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::client::legacy::Client;
use hyper_util::rt::TokioExecutor;
use std::error::Error;

pub type ForwardResult<T> = Result<T, Box<dyn Error + Send + Sync>>;

#[derive(Clone)]
pub struct HttpForwarder {
    http1: Client<HttpConnector, Body>,
    grpc_h2c: Client<HttpConnector, Body>,
}

impl HttpForwarder {
    pub fn new() -> Self {
        let http1 = Client::builder(TokioExecutor::new()).build_http();

        let mut grpc_builder = Client::builder(TokioExecutor::new());
        grpc_builder.http2_only(true);
        let grpc_h2c = grpc_builder.build_http();

        Self { http1, grpc_h2c }
    }

    pub async fn forward(
        &self,
        method: Method,
        uri: Uri,
        headers: &HeaderMap,
        body: Body,
    ) -> ForwardResult<Response<Body>> {
        let is_grpc = is_grpc_request(headers);
        let version = if is_grpc {
            Version::HTTP_2
        } else {
            Version::HTTP_11
        };
        let mut request = Request::builder().method(method).uri(uri).version(version);

        for (name, value) in headers {
            if name == header::HOST || is_hop_by_hop_header(name, is_grpc, value) {
                continue;
            }
            request = request.header(name, value);
        }

        if is_grpc && !headers.contains_key(header::TE) {
            request = request.header(header::TE, "trailers");
        }

        let request = request.body(body)?;
        let upstream_response = if is_grpc {
            self.grpc_h2c.request(request).await?
        } else {
            self.http1.request(request).await?
        };

        let (parts, upstream_body) = upstream_response.into_parts();
        Ok(Response::from_parts(parts, Body::new(upstream_body)))
    }
}

impl Default for HttpForwarder {
    fn default() -> Self {
        Self::new()
    }
}

fn is_grpc_request(headers: &HeaderMap) -> bool {
    headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(|value| {
            value.to_ascii_lowercase().starts_with("application/grpc")
                && !value
                    .to_ascii_lowercase()
                    .starts_with("application/grpc-web")
        })
        .unwrap_or(false)
}

fn is_hop_by_hop_header(name: &HeaderName, is_grpc: bool, value: &HeaderValue) -> bool {
    if name == header::TE {
        return !is_grpc || !value.as_bytes().eq_ignore_ascii_case(b"trailers");
    }

    name == header::CONNECTION
        || name.as_str().eq_ignore_ascii_case("keep-alive")
        || name == header::PROXY_AUTHENTICATE
        || name == header::PROXY_AUTHORIZATION
        || name == header::TRAILER
        || name == header::TRANSFER_ENCODING
        || name == header::UPGRADE
}

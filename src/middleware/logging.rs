use axum::{
    body::Body,
    http::{Method, Request, Response, Uri},
};
use std::{
    future::Future,
    pin::Pin,
    task::{Context, Poll},
    time::Instant,
};
use tower::{Layer, Service};

use super::request_id::RequestId;

#[derive(Clone)]
pub struct RequestLoggingLayer;

impl RequestLoggingLayer {
    pub fn new() -> Self {
        Self
    }
}

impl<S> Layer<S> for RequestLoggingLayer {
    type Service = RequestLoggingMiddleware<S>;

    fn layer(&self, inner: S) -> Self::Service {
        RequestLoggingMiddleware { inner }
    }
}

#[derive(Clone)]
pub struct RequestLoggingMiddleware<S> {
    inner: S,
}

impl<S> Service<Request<Body>> for RequestLoggingMiddleware<S>
where
    S: Service<Request<Body>, Response = Response<Body>> + Clone + Send + 'static,
    S::Future: Send + 'static,
{
    type Response = Response<Body>;
    type Error = S::Error;
    type Future = Pin<Box<dyn Future<Output = Result<Self::Response, Self::Error>> + Send>>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, req: Request<Body>) -> Self::Future {
        let method = req.method().clone();
        let uri = req.uri().clone();
        let request_id = req
            .extensions()
            .get::<RequestId>()
            .map(|r| r.0.clone())
            .unwrap_or_else(|| "-".to_string());

        let user_agent = req
            .headers()
            .get("user-agent")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("-")
            .to_string();

        let start = Instant::now();
        let mut inner = self.inner.clone();

        Box::pin(async move {
            let response = inner.call(req).await?;
            let duration = start.elapsed();
            let status = response.status().as_u16();

            log_request(
                &method,
                &uri,
                status,
                duration.as_millis(),
                &request_id,
                &user_agent,
            );

            Ok(response)
        })
    }
}

fn log_request(
    method: &Method,
    uri: &Uri,
    status: u16,
    duration_ms: u128,
    request_id: &str,
    user_agent: &str,
) {
    let path = uri.path();

    if path == "/healthz" || path == "/metrics" {
        tracing::debug!(
            method = %method,
            path = %path,
            status = status,
            duration_ms = duration_ms,
            request_id = request_id,
            "health/metrics probe"
        );
        return;
    }

    if status >= 500 {
        tracing::error!(
            method = %method,
            path = %path,
            status = status,
            duration_ms = duration_ms,
            request_id = request_id,
            user_agent = user_agent,
            "request completed with server error"
        );
    } else if status >= 400 {
        tracing::warn!(
            method = %method,
            path = %path,
            status = status,
            duration_ms = duration_ms,
            request_id = request_id,
            "request completed with client error"
        );
    } else {
        tracing::info!(
            method = %method,
            path = %path,
            status = status,
            duration_ms = duration_ms,
            request_id = request_id,
            "request completed"
        );
    }
}

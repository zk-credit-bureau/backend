use axum::{
    body::Body,
    http::{header, Method, Request, Response, StatusCode},
    response::IntoResponse,
    Json,
};
use serde_json::json;
use std::{
    future::Future,
    pin::Pin,
    task::{Context, Poll},
};
use tower::{Layer, Service};

#[derive(Clone)]
pub struct ContentTypeCheckLayer;

impl ContentTypeCheckLayer {
    pub fn new() -> Self {
        Self
    }
}

impl<S> Layer<S> for ContentTypeCheckLayer {
    type Service = ContentTypeCheckMiddleware<S>;

    fn layer(&self, inner: S) -> Self::Service {
        ContentTypeCheckMiddleware { inner }
    }
}

#[derive(Clone)]
pub struct ContentTypeCheckMiddleware<S> {
    inner: S,
}

impl<S> Service<Request<Body>> for ContentTypeCheckMiddleware<S>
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
        let needs_content_type = matches!(
            *req.method(),
            Method::POST | Method::PUT | Method::PATCH
        );

        if needs_content_type {
            let content_type = req
                .headers()
                .get(header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("");

            let is_json = content_type.starts_with("application/json");
            let is_form = content_type.starts_with("application/x-www-form-urlencoded");
            let is_multipart = content_type.starts_with("multipart/form-data");

            if !is_json && !is_form && !is_multipart && !content_type.is_empty() {
                return Box::pin(async move {
                    let body = json!({
                        "error": "unsupported_media_type",
                        "code": 415,
                        "message": "Content-Type must be application/json, application/x-www-form-urlencoded, or multipart/form-data",
                    });
                    Ok(
                        (StatusCode::UNSUPPORTED_MEDIA_TYPE, Json(body))
                            .into_response()
                            .map(Body::new),
                    )
                });
            }
        }

        let mut inner = self.inner.clone();
        Box::pin(async move { inner.call(req).await })
    }
}

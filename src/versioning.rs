use axum::{
    body::Body,
    http::{Request, Response},
};
use std::{
    future::Future,
    pin::Pin,
    task::{Context, Poll},
};
use tower::{Layer, Service};

pub const CURRENT_API_VERSION: &str = "v1";

#[derive(Clone)]
pub struct ApiVersionLayer {
    version: String,
}

impl ApiVersionLayer {
    pub fn new(version: &str) -> Self {
        Self {
            version: version.to_string(),
        }
    }
}

impl<S> Layer<S> for ApiVersionLayer {
    type Service = ApiVersionMiddleware<S>;

    fn layer(&self, inner: S) -> Self::Service {
        ApiVersionMiddleware {
            inner,
            version: self.version.clone(),
        }
    }
}

#[derive(Clone)]
pub struct ApiVersionMiddleware<S> {
    inner: S,
    version: String,
}

impl<S> Service<Request<Body>> for ApiVersionMiddleware<S>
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
        let version = self.version.clone();
        let mut inner = self.inner.clone();

        Box::pin(async move {
            let mut response = inner.call(req).await?;
            response.headers_mut().insert(
                "x-api-version",
                version.parse().unwrap(),
            );
            Ok(response)
        })
    }
}

pub fn strip_version_prefix(path: &str) -> &str {
    if let Some(rest) = path.strip_prefix("/v1/") {
        rest
    } else if let Some(rest) = path.strip_prefix("/v1") {
        rest
    } else {
        path
    }
}

pub fn is_versioned_path(path: &str) -> bool {
    path.starts_with("/v1/") || path.starts_with("/v1")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_version_prefix_works() {
        assert_eq!(strip_version_prefix("/v1/users"), "users");
        assert_eq!(strip_version_prefix("/v1/"), "");
        assert_eq!(strip_version_prefix("/users"), "/users");
    }

    #[test]
    fn is_versioned_path_works() {
        assert!(is_versioned_path("/v1/users"));
        assert!(is_versioned_path("/v1"));
        assert!(!is_versioned_path("/users"));
    }
}

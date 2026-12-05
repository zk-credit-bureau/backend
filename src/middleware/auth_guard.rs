use axum::{
    body::Body,
    http::{Request, Response, StatusCode},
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

use crate::auth::jwt;

#[derive(Clone)]
pub struct AuthGuardLayer {
    jwt_secret: String,
}

impl AuthGuardLayer {
    pub fn new(jwt_secret: String) -> Self {
        Self { jwt_secret }
    }
}

impl<S> Layer<S> for AuthGuardLayer {
    type Service = AuthGuardMiddleware<S>;

    fn layer(&self, inner: S) -> Self::Service {
        AuthGuardMiddleware {
            inner,
            jwt_secret: self.jwt_secret.clone(),
        }
    }
}

#[derive(Clone)]
pub struct AuthGuardMiddleware<S> {
    inner: S,
    jwt_secret: String,
}

impl<S> Service<Request<Body>> for AuthGuardMiddleware<S>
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
        let auth_header = req
            .headers()
            .get("authorization")
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string());

        let token = auth_header.as_deref().and_then(|h| h.strip_prefix("Bearer "));

        match token {
            Some(token) => match jwt::validate_token(token, &self.jwt_secret) {
                Ok(claims) => {
                    let mut req = req;
                    req.extensions_mut().insert(claims);
                    let mut inner = self.inner.clone();
                    Box::pin(async move { inner.call(req).await })
                }
                Err(_) => Box::pin(async {
                    Ok(unauthorized_response("Invalid or expired token"))
                }),
            },
            None => Box::pin(async {
                Ok(unauthorized_response("Missing Authorization header"))
            }),
        }
    }
}

fn unauthorized_response(message: &str) -> Response<Body> {
    let body = json!({
        "error": "unauthorized",
        "code": 401,
        "message": message,
    });
    (StatusCode::UNAUTHORIZED, Json(body))
        .into_response()
        .map(Body::new)
}

pub async fn require_auth<B>(
    req: Request<B>,
    next: axum::middleware::Next,
) -> Result<Response<Body>, StatusCode>
where
    B: Send + 'static,
{
    let has_claims = req.extensions().get::<crate::auth::Claims>().is_some();
    if has_claims {
        Ok(next.run(req).await)
    } else {
        Err(StatusCode::UNAUTHORIZED)
    }
}

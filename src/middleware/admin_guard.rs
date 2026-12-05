use axum::{
    body::Body,
    http::{Request, Response, StatusCode},
    response::IntoResponse,
    Json,
};
use serde_json::json;

use crate::auth::Claims;
use crate::models::user::UserRole;

pub async fn require_admin(
    req: Request<Body>,
    next: axum::middleware::Next,
) -> Result<Response<Body>, Response<Body>> {
    let claims = req.extensions().get::<Claims>();

    match claims {
        Some(claims) if claims.role == UserRole::Admin.as_str() => Ok(next.run(req).await),
        Some(_) => Err(forbidden_response("Admin access required")),
        None => Err(unauthorized_response()),
    }
}

pub async fn require_verifier_or_admin(
    req: Request<Body>,
    next: axum::middleware::Next,
) -> Result<Response<Body>, Response<Body>> {
    let claims = req.extensions().get::<Claims>();

    match claims {
        Some(claims) => {
            let role = &claims.role;
            if role == UserRole::Admin.as_str() || role == UserRole::Verifier.as_str() {
                Ok(next.run(req).await)
            } else {
                Err(forbidden_response("Admin or Verifier access required"))
            }
        }
        None => Err(unauthorized_response()),
    }
}

pub async fn require_operator_or_above(
    req: Request<Body>,
    next: axum::middleware::Next,
) -> Result<Response<Body>, Response<Body>> {
    let claims = req.extensions().get::<Claims>();

    match claims {
        Some(claims) => {
            let role = &claims.role;
            if role == UserRole::Admin.as_str()
                || role == UserRole::Verifier.as_str()
                || role == "operator"
            {
                Ok(next.run(req).await)
            } else {
                Err(forbidden_response("Operator access or above required"))
            }
        }
        None => Err(unauthorized_response()),
    }
}

fn forbidden_response(message: &str) -> Response<Body> {
    let body = json!({
        "error": "forbidden",
        "code": 403,
        "message": message,
    });
    (StatusCode::FORBIDDEN, Json(body))
        .into_response()
        .map(Body::new)
}

fn unauthorized_response() -> Response<Body> {
    let body = json!({
        "error": "unauthorized",
        "code": 401,
        "message": "Authentication required",
    });
    (StatusCode::UNAUTHORIZED, Json(body))
        .into_response()
        .map(Body::new)
}

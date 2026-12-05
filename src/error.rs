use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::Serialize;

#[derive(Debug)]
pub enum AppError {
    NotFound(String),
    Unauthorized(String),
    BadRequest(String),
    InternalError(String),
    ConflictError(String),
    RateLimited,
    ProofGenerationFailed(String),
    ContractInteractionFailed(String),
}

#[derive(Serialize)]
struct ErrorBody {
    error: String,
    code: u16,
    message: String,
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, error_type, message) = match self {
            AppError::NotFound(msg) => (StatusCode::NOT_FOUND, "not_found", msg),
            AppError::Unauthorized(msg) => (StatusCode::UNAUTHORIZED, "unauthorized", msg),
            AppError::BadRequest(msg) => (StatusCode::BAD_REQUEST, "bad_request", msg),
            AppError::InternalError(msg) => {
                tracing::error!("Internal error: {msg}");
                (StatusCode::INTERNAL_SERVER_ERROR, "internal_error", msg)
            }
            AppError::ConflictError(msg) => (StatusCode::CONFLICT, "conflict", msg),
            AppError::RateLimited => (
                StatusCode::TOO_MANY_REQUESTS,
                "rate_limited",
                "Too many requests, please try again later".into(),
            ),
            AppError::ProofGenerationFailed(msg) => {
                (StatusCode::INTERNAL_SERVER_ERROR, "proof_generation_failed", msg)
            }
            AppError::ContractInteractionFailed(msg) => {
                (StatusCode::BAD_GATEWAY, "contract_interaction_failed", msg)
            }
        };

        let body = ErrorBody {
            error: error_type.into(),
            code: status.as_u16(),
            message,
        };

        (status, Json(body)).into_response()
    }
}

impl From<anyhow::Error> for AppError {
    fn from(err: anyhow::Error) -> Self {
        AppError::InternalError(err.to_string())
    }
}

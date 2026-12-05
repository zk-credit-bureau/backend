use axum::extract::FromRequestParts;
use axum::http::request::Parts;

use crate::auth::middleware::FromRef;
use crate::error::AppError;
use crate::state::AppState;

pub struct ApiKeyAuth {
    pub service_name: String,
}

impl<S> FromRequestParts<S> for ApiKeyAuth
where
    S: Send + Sync,
    AppState: FromRef<S>,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let app_state = AppState::from_ref(state);

        let api_key = parts
            .headers
            .get("x-api-key")
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| AppError::Unauthorized("Missing X-Api-Key header".into()))?;

        let service_name = app_state
            .validate_api_key(api_key)
            .ok_or_else(|| AppError::Unauthorized("Invalid API key".into()))?;

        Ok(ApiKeyAuth { service_name })
    }
}

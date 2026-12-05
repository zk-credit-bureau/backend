use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};

use crate::auth::claims::Claims;
use crate::error::AppError;
use crate::models::UserRole;

const TOKEN_TTL_SECS: u64 = 86400; // 24 hours
const REFRESH_TTL_SECS: u64 = 604800; // 7 days

pub fn create_access_token(
    secret: &str,
    user_id: &str,
    stellar_address: &str,
    role: UserRole,
) -> Result<String, AppError> {
    let claims = Claims::new(user_id, stellar_address, role, TOKEN_TTL_SECS);
    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(|e| AppError::InternalError(format!("Failed to create token: {e}")))
}

pub fn create_refresh_token(
    secret: &str,
    user_id: &str,
    stellar_address: &str,
    role: UserRole,
) -> Result<String, AppError> {
    let claims = Claims::new(user_id, stellar_address, role, REFRESH_TTL_SECS);
    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(|e| AppError::InternalError(format!("Failed to create refresh token: {e}")))
}

pub fn validate_token(secret: &str, token: &str) -> Result<Claims, AppError> {
    let mut validation = Validation::default();
    validation.validate_exp = true;

    let token_data = decode::<Claims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &validation,
    )
    .map_err(|e| match e.kind() {
        jsonwebtoken::errors::ErrorKind::ExpiredSignature => {
            AppError::Unauthorized("Token expired".into())
        }
        jsonwebtoken::errors::ErrorKind::InvalidToken => {
            AppError::Unauthorized("Invalid token".into())
        }
        _ => AppError::Unauthorized(format!("Token validation failed: {e}")),
    })?;

    Ok(token_data.claims)
}

use axum::{extract::State, routing::post, Json, Router};
use serde::{Deserialize, Serialize};

use crate::auth::jwt;
use crate::auth::AuthUser;
use crate::db;
use crate::error::AppError;
use crate::models::CreateUserRequest;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/auth/challenge", post(request_challenge))
        .route("/auth/verify", post(verify_challenge))
        .route("/auth/refresh", post(refresh_token))
}

#[derive(Deserialize)]
struct ChallengeRequest {
    stellar_address: String,
}

#[derive(Serialize)]
struct ChallengeResponse {
    nonce: String,
    expires_in: u64,
}

async fn request_challenge(
    State(state): State<AppState>,
    Json(req): Json<ChallengeRequest>,
) -> Result<Json<ChallengeResponse>, AppError> {
    if req.stellar_address.len() != 56 || !req.stellar_address.starts_with('G') {
        return Err(AppError::BadRequest("Invalid Stellar address format".into()));
    }

    let nonce = state.challenge_store.create_challenge(&req.stellar_address).await;

    Ok(Json(ChallengeResponse {
        nonce,
        expires_in: 300,
    }))
}

#[derive(Deserialize)]
struct VerifyRequest {
    stellar_address: String,
    public_key: String,
    signed_nonce: String,
}

#[derive(Serialize)]
struct AuthTokenResponse {
    access_token: String,
    refresh_token: String,
    token_type: String,
    expires_in: u64,
    user: crate::models::User,
}

async fn verify_challenge(
    State(state): State<AppState>,
    Json(req): Json<VerifyRequest>,
) -> Result<Json<AuthTokenResponse>, AppError> {
    state
        .challenge_store
        .verify_challenge(&req.stellar_address, &req.signed_nonce, &req.public_key)
        .await?;

    let user = match db::users::get_user_by_address(&state.db, &req.stellar_address).await? {
        Some(user) => user,
        None => {
            let create_req = CreateUserRequest {
                stellar_address: req.stellar_address.clone(),
                public_key: req.public_key.clone(),
                display_name: None,
            };
            db::users::create_user(&state.db, &create_req).await?
        }
    };

    let access_token = jwt::create_access_token(
        &state.jwt_secret,
        &user.id,
        &user.stellar_address,
        user.role.clone(),
    )?;

    let refresh_token = jwt::create_refresh_token(
        &state.jwt_secret,
        &user.id,
        &user.stellar_address,
        user.role.clone(),
    )?;

    Ok(Json(AuthTokenResponse {
        access_token,
        refresh_token,
        token_type: "Bearer".into(),
        expires_in: 86400,
        user,
    }))
}

#[derive(Deserialize)]
struct RefreshRequest {
    refresh_token: String,
}

async fn refresh_token(
    State(state): State<AppState>,
    Json(req): Json<RefreshRequest>,
) -> Result<Json<AuthTokenResponse>, AppError> {
    let claims = jwt::validate_token(&state.jwt_secret, &req.refresh_token)?;

    let user_id = claims.sub.parse::<uuid::Uuid>()
        .map_err(|_| AppError::Unauthorized("Invalid token subject".into()))?;

    let user = db::users::get_user_by_id(&state.db, user_id).await?;

    let access_token = jwt::create_access_token(
        &state.jwt_secret,
        &user.id,
        &user.stellar_address,
        user.role.clone(),
    )?;

    let refresh_token = jwt::create_refresh_token(
        &state.jwt_secret,
        &user.id,
        &user.stellar_address,
        user.role.clone(),
    )?;

    Ok(Json(AuthTokenResponse {
        access_token,
        refresh_token,
        token_type: "Bearer".into(),
        expires_in: 86400,
        user,
    }))
}

use axum::{
    extract::{Path, Query, State},
    routing::{get, put},
    Json, Router,
};
use uuid::Uuid;

use crate::auth::{AuthUser, Claims};
use crate::db;
use crate::error::AppError;
use crate::models::{
    PaginatedResponse, PaginationParams, UpdateUserRequest,
};
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/users/me", get(get_me).put(update_me))
        .route("/users/:id/attestations", get(list_attestations))
        .route("/users/:id/credit-lines", get(list_credit_lines))
        .route("/users/:id/transactions", get(list_transactions))
        .route("/users/:id/notifications", get(list_notifications))
        .route("/users/:id/notifications/:nid/read", put(mark_notification_read))
        .route("/users/:id/notifications/read-all", put(mark_all_notifications_read))
}

async fn get_me(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
) -> Result<Json<crate::models::User>, AppError> {
    let user_id = parse_uuid(&claims.sub)?;
    let user = db::users::get_user_by_id(&state.db, user_id).await?;
    Ok(Json(user))
}

async fn update_me(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Json(req): Json<UpdateUserRequest>,
) -> Result<Json<crate::models::User>, AppError> {
    let user_id = parse_uuid(&claims.sub)?;
    let user = db::users::update_user_display_name(
        &state.db,
        user_id,
        req.display_name.as_deref(),
    )
    .await?;
    Ok(Json(user))
}

async fn list_attestations(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(id): Path<String>,
    Query(pagination): Query<PaginationParams>,
) -> Result<Json<PaginatedResponse<crate::models::CreditAttestation>>, AppError> {
    let user_id = authorize_user_access(&claims, &id)?;
    let (attestations, total) = db::attestations::list_user_attestations(
        &state.db,
        user_id,
        pagination.offset() as i64,
        pagination.per_page() as i64,
    )
    .await?;

    Ok(Json(PaginatedResponse::new(
        attestations,
        pagination.page(),
        pagination.per_page(),
        total as u64,
    )))
}

async fn list_credit_lines(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(id): Path<String>,
    Query(pagination): Query<PaginationParams>,
) -> Result<Json<PaginatedResponse<crate::models::CreditLine>>, AppError> {
    let user_id = authorize_user_access(&claims, &id)?;
    let (lines, total) = db::credit_lines::list_user_credit_lines(
        &state.db,
        user_id,
        pagination.offset() as i64,
        pagination.per_page() as i64,
    )
    .await?;

    Ok(Json(PaginatedResponse::new(
        lines,
        pagination.page(),
        pagination.per_page(),
        total as u64,
    )))
}

#[derive(serde::Deserialize)]
struct TransactionQuery {
    #[serde(flatten)]
    pagination: PaginationParams,
    tx_type: Option<String>,
}

async fn list_transactions(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(id): Path<String>,
    Query(query): Query<TransactionQuery>,
) -> Result<Json<PaginatedResponse<crate::models::Transaction>>, AppError> {
    let user_id = authorize_user_access(&claims, &id)?;
    let (txs, total) = db::transactions::list_user_transactions(
        &state.db,
        user_id,
        query.tx_type.as_deref(),
        query.pagination.offset() as i64,
        query.pagination.per_page() as i64,
    )
    .await?;

    Ok(Json(PaginatedResponse::new(
        txs,
        query.pagination.page(),
        query.pagination.per_page(),
        total as u64,
    )))
}

#[derive(serde::Deserialize)]
struct NotificationQuery {
    #[serde(flatten)]
    pagination: PaginationParams,
    unread_only: Option<bool>,
}

async fn list_notifications(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(id): Path<String>,
    Query(query): Query<NotificationQuery>,
) -> Result<Json<PaginatedResponse<crate::models::Notification>>, AppError> {
    let user_id = authorize_user_access(&claims, &id)?;
    let (notifications, total) = db::notifications::list_user_notifications(
        &state.db,
        user_id,
        query.unread_only.unwrap_or(false),
        query.pagination.offset() as i64,
        query.pagination.per_page() as i64,
    )
    .await?;

    Ok(Json(PaginatedResponse::new(
        notifications,
        query.pagination.page(),
        query.pagination.per_page(),
        total as u64,
    )))
}

async fn mark_notification_read(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path((id, nid)): Path<(String, String)>,
) -> Result<Json<serde_json::Value>, AppError> {
    let user_id = authorize_user_access(&claims, &id)?;
    let notification_id = parse_uuid(&nid)?;
    db::notifications::mark_read(&state.db, notification_id, user_id).await?;
    Ok(Json(serde_json::json!({ "status": "ok" })))
}

async fn mark_all_notifications_read(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, AppError> {
    let user_id = authorize_user_access(&claims, &id)?;
    let count = db::notifications::mark_all_read(&state.db, user_id).await?;
    Ok(Json(serde_json::json!({ "status": "ok", "marked_read": count })))
}

fn parse_uuid(s: &str) -> Result<Uuid, AppError> {
    s.parse::<Uuid>()
        .map_err(|_| AppError::BadRequest("Invalid UUID format".into()))
}

fn authorize_user_access(claims: &Claims, target_id: &str) -> Result<Uuid, AppError> {
    let target = parse_uuid(target_id)?;
    let caller = parse_uuid(&claims.sub)?;

    if caller != target && !claims.is_admin() {
        return Err(AppError::Unauthorized("Cannot access another user's data".into()));
    }

    Ok(target)
}

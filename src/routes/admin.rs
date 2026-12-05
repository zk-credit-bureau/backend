use axum::{
    extract::{Path, Query, State},
    routing::{get, put},
    Json, Router,
};
use serde::Serialize;
use uuid::Uuid;

use crate::auth::AdminUser;
use crate::db;
use crate::error::AppError;
use crate::models::{PaginatedResponse, PaginationParams, UserRole};
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/admin/stats", get(get_system_stats))
        .route("/admin/users", get(list_all_users))
        .route("/admin/users/:id/role", put(update_user_role))
        .route("/admin/at-risk", get(get_at_risk_credit_lines))
        .route("/admin/data-sources", get(list_data_sources).post(register_data_source))
}

async fn get_system_stats(
    State(state): State<AppState>,
    AdminUser(_claims): AdminUser,
) -> Result<Json<SystemStats>, AppError> {
    let user_count: i64 = sqlx::query_scalar!("SELECT COUNT(*) FROM users")
        .fetch_one(&state.db)
        .await
        .map_err(|e| AppError::InternalError(e.to_string()))?
        .unwrap_or(0);

    let attestation_count: i64 = sqlx::query_scalar!("SELECT COUNT(*) FROM attestations WHERE active = true")
        .fetch_one(&state.db)
        .await
        .map_err(|e| AppError::InternalError(e.to_string()))?
        .unwrap_or(0);

    let pending_proofs: i64 = sqlx::query_scalar!("SELECT COUNT(*) FROM proof_requests WHERE status IN ('pending', 'generating')")
        .fetch_one(&state.db)
        .await
        .map_err(|e| AppError::InternalError(e.to_string()))?
        .unwrap_or(0);

    let open_disputes: i64 = sqlx::query_scalar!("SELECT COUNT(*) FROM disputes WHERE status IN ('open', 'under_review')")
        .fetch_one(&state.db)
        .await
        .map_err(|e| AppError::InternalError(e.to_string()))?
        .unwrap_or(0);

    let active_credit_lines: i64 = sqlx::query_scalar!("SELECT COUNT(*) FROM credit_lines WHERE status = 'active'")
        .fetch_one(&state.db)
        .await
        .map_err(|e| AppError::InternalError(e.to_string()))?
        .unwrap_or(0);

    let total_deposits: i64 = sqlx::query_scalar!("SELECT COALESCE(SUM(total_deposits), 0) FROM lending_pools WHERE active = true")
        .fetch_one(&state.db)
        .await
        .map_err(|e| AppError::InternalError(e.to_string()))?
        .unwrap_or(0);

    let total_borrows: i64 = sqlx::query_scalar!("SELECT COALESCE(SUM(total_borrows), 0) FROM lending_pools WHERE active = true")
        .fetch_one(&state.db)
        .await
        .map_err(|e| AppError::InternalError(e.to_string()))?
        .unwrap_or(0);

    Ok(Json(SystemStats {
        total_users: user_count as u64,
        active_attestations: attestation_count as u64,
        pending_proofs: pending_proofs as u64,
        open_disputes: open_disputes as u64,
        active_credit_lines: active_credit_lines as u64,
        total_deposits: total_deposits as u64,
        total_borrows: total_borrows as u64,
        protocol_utilization: if total_deposits > 0 {
            total_borrows as f64 / total_deposits as f64
        } else {
            0.0
        },
    }))
}

#[derive(Serialize)]
struct SystemStats {
    total_users: u64,
    active_attestations: u64,
    pending_proofs: u64,
    open_disputes: u64,
    active_credit_lines: u64,
    total_deposits: u64,
    total_borrows: u64,
    protocol_utilization: f64,
}

async fn list_all_users(
    State(state): State<AppState>,
    AdminUser(_claims): AdminUser,
    Query(pagination): Query<PaginationParams>,
) -> Result<Json<PaginatedResponse<crate::models::User>>, AppError> {
    let (users, total) = db::users::list_users(
        &state.db,
        pagination.offset() as i64,
        pagination.per_page() as i64,
    )
    .await?;

    Ok(Json(PaginatedResponse::new(
        users,
        pagination.page(),
        pagination.per_page(),
        total as u64,
    )))
}

#[derive(serde::Deserialize)]
struct RoleUpdateRequest {
    role: UserRole,
}

async fn update_user_role(
    State(state): State<AppState>,
    AdminUser(_claims): AdminUser,
    Path(id): Path<String>,
    Json(req): Json<RoleUpdateRequest>,
) -> Result<Json<crate::models::User>, AppError> {
    let user_id = id.parse::<Uuid>()
        .map_err(|_| AppError::BadRequest("Invalid user ID".into()))?;

    let user = db::users::update_user_role(&state.db, user_id, &req.role).await?;
    Ok(Json(user))
}

#[derive(serde::Deserialize)]
struct AtRiskQuery {
    threshold: Option<f64>,
    limit: Option<i64>,
}

async fn get_at_risk_credit_lines(
    State(state): State<AppState>,
    AdminUser(_claims): AdminUser,
    Query(query): Query<AtRiskQuery>,
) -> Result<Json<Vec<crate::models::CreditLine>>, AppError> {
    let threshold = query.threshold.unwrap_or(1.5);
    let limit = query.limit.unwrap_or(50).min(200);

    let lines = db::credit_lines::get_at_risk_credit_lines(&state.db, threshold, limit).await?;
    Ok(Json(lines))
}

#[derive(serde::Deserialize)]
struct RegisterDataSourceRequest {
    name: String,
    source_type: String,
    endpoint: String,
    weight: f64,
}

async fn list_data_sources(
    State(state): State<AppState>,
    AdminUser(_claims): AdminUser,
) -> Result<Json<Vec<DataSourceInfo>>, AppError> {
    let rows = sqlx::query!(
        "SELECT id, name, source_type, endpoint, weight, active, last_fetched_at FROM data_sources ORDER BY weight DESC"
    )
    .fetch_all(&state.db)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?;

    let sources = rows
        .into_iter()
        .map(|r| DataSourceInfo {
            id: r.id.to_string(),
            name: r.name,
            source_type: r.source_type,
            endpoint: r.endpoint,
            weight: r.weight,
            active: r.active,
            last_fetched_at: r.last_fetched_at.map(|t| t.timestamp()),
        })
        .collect();

    Ok(Json(sources))
}

#[derive(Serialize)]
struct DataSourceInfo {
    id: String,
    name: String,
    source_type: String,
    endpoint: String,
    weight: f64,
    active: bool,
    last_fetched_at: Option<i64>,
}

async fn register_data_source(
    State(state): State<AppState>,
    AdminUser(_claims): AdminUser,
    Json(req): Json<RegisterDataSourceRequest>,
) -> Result<Json<DataSourceInfo>, AppError> {
    if req.weight <= 0.0 || req.weight > 10.0 {
        return Err(AppError::BadRequest("Weight must be between 0 and 10".into()));
    }

    let id = uuid::Uuid::new_v4();
    let now = chrono::Utc::now();

    sqlx::query!(
        "INSERT INTO data_sources (id, name, source_type, endpoint, weight, active, created_at) VALUES ($1, $2, $3, $4, $5, true, $6)",
        id,
        req.name,
        req.source_type,
        req.endpoint,
        req.weight,
        now,
    )
    .execute(&state.db)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?;

    Ok(Json(DataSourceInfo {
        id: id.to_string(),
        name: req.name,
        source_type: req.source_type,
        endpoint: req.endpoint,
        weight: req.weight,
        active: true,
        last_fetched_at: None,
    }))
}

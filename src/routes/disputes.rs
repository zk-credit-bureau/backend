use axum::{
    extract::{Path, Query, State},
    routing::{get, post, put},
    Json, Router,
};
use uuid::Uuid;

use crate::auth::{AdminUser, AuthUser};
use crate::db;
use crate::error::AppError;
use crate::models::{
    DisputeOutcome, DisputeStatus, FileDisputeRequest, PaginatedResponse,
    PaginationParams, ResolveDisputeRequest,
};
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/disputes", post(file_dispute).get(list_disputes))
        .route("/disputes/:id", get(get_dispute))
        .route("/disputes/:id/resolve", put(resolve_dispute))
        .route("/disputes/:id/escalate", put(escalate_dispute))
}

async fn file_dispute(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Json(req): Json<FileDisputeRequest>,
) -> Result<Json<crate::models::Dispute>, AppError> {
    let challenger_id = claims.sub.parse::<Uuid>()
        .map_err(|_| AppError::BadRequest("Invalid user ID".into()))?;
    let subject_id = req.subject_id.parse::<Uuid>()
        .map_err(|_| AppError::BadRequest("Invalid subject ID".into()))?;

    if challenger_id == subject_id {
        return Err(AppError::BadRequest("Cannot file a dispute against yourself".into()));
    }

    let attestation_id = req
        .attestation_id
        .as_ref()
        .map(|a| a.parse::<Uuid>())
        .transpose()
        .map_err(|_| AppError::BadRequest("Invalid attestation ID".into()))?;

    if req.description.len() < 20 {
        return Err(AppError::BadRequest("Dispute description must be at least 20 characters".into()));
    }

    let dispute = db::disputes::create_dispute(
        &state.db,
        challenger_id,
        subject_id,
        attestation_id,
        &req.reason,
        &req.description,
        req.evidence_hash.as_deref(),
    )
    .await?;

    let notifier = crate::services::notification::NotificationService::new(state.db.clone());
    let _ = notifier.notify_dispute_filed(subject_id, &dispute.id).await;

    Ok(Json(dispute))
}

#[derive(serde::Deserialize)]
struct DisputeListQuery {
    #[serde(flatten)]
    pagination: PaginationParams,
    status: Option<String>,
}

async fn list_disputes(
    State(state): State<AppState>,
    AuthUser(_claims): AuthUser,
    Query(query): Query<DisputeListQuery>,
) -> Result<Json<PaginatedResponse<crate::models::Dispute>>, AppError> {
    let (disputes, total) = db::disputes::list_disputes(
        &state.db,
        query.status.as_deref(),
        query.pagination.offset() as i64,
        query.pagination.per_page() as i64,
    )
    .await?;

    Ok(Json(PaginatedResponse::new(
        disputes,
        query.pagination.page(),
        query.pagination.per_page(),
        total as u64,
    )))
}

async fn get_dispute(
    State(state): State<AppState>,
    AuthUser(_claims): AuthUser,
    Path(id): Path<String>,
) -> Result<Json<crate::models::Dispute>, AppError> {
    let dispute_id = id.parse::<Uuid>()
        .map_err(|_| AppError::BadRequest("Invalid dispute ID".into()))?;

    let dispute = db::disputes::get_dispute(&state.db, dispute_id).await?;
    Ok(Json(dispute))
}

async fn resolve_dispute(
    State(state): State<AppState>,
    AdminUser(claims): AdminUser,
    Path(id): Path<String>,
    Json(req): Json<ResolveDisputeRequest>,
) -> Result<Json<crate::models::Dispute>, AppError> {
    let dispute_id = id.parse::<Uuid>()
        .map_err(|_| AppError::BadRequest("Invalid dispute ID".into()))?;
    let resolver_id = claims.sub.parse::<Uuid>()
        .map_err(|_| AppError::BadRequest("Invalid user ID".into()))?;

    let existing = db::disputes::get_dispute(&state.db, dispute_id).await?;
    if existing.status == DisputeStatus::Resolved || existing.status == DisputeStatus::Rejected {
        return Err(AppError::ConflictError("Dispute already resolved".into()));
    }

    let new_status = match req.outcome {
        DisputeOutcome::Valid => {
            if let Some(att_id) = &existing.attestation_id {
                let att_uuid = att_id.parse::<Uuid>()
                    .map_err(|_| AppError::InternalError("Invalid attestation ID".into()))?;
                db::attestations::deactivate_attestation(&state.db, att_uuid).await?;
            }
            DisputeStatus::Resolved
        }
        DisputeOutcome::Invalid => DisputeStatus::Rejected,
        DisputeOutcome::Escalate => DisputeStatus::Escalated,
    };

    let dispute = db::disputes::resolve_dispute(
        &state.db,
        dispute_id,
        resolver_id,
        &new_status,
        &req.resolution_note,
    )
    .await?;

    let notifier = crate::services::notification::NotificationService::new(state.db.clone());
    let challenger_id = existing.challenger_id.parse::<Uuid>()
        .map_err(|_| AppError::InternalError("Invalid challenger ID".into()))?;
    let outcome_str = match req.outcome {
        DisputeOutcome::Valid => "valid — attestation deactivated",
        DisputeOutcome::Invalid => "invalid — no action taken",
        DisputeOutcome::Escalate => "escalated for further review",
    };
    let _ = notifier.notify_dispute_resolved(challenger_id, &dispute.id, outcome_str).await;

    Ok(Json(dispute))
}

async fn escalate_dispute(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(id): Path<String>,
) -> Result<Json<crate::models::Dispute>, AppError> {
    let dispute_id = id.parse::<Uuid>()
        .map_err(|_| AppError::BadRequest("Invalid dispute ID".into()))?;
    let user_id = claims.sub.parse::<Uuid>()
        .map_err(|_| AppError::BadRequest("Invalid user ID".into()))?;

    let existing = db::disputes::get_dispute(&state.db, dispute_id).await?;
    if existing.challenger_id != claims.sub && !claims.is_admin() {
        return Err(AppError::Unauthorized("Can only escalate your own disputes".into()));
    }

    if existing.status != DisputeStatus::Open && existing.status != DisputeStatus::UnderReview {
        return Err(AppError::BadRequest("Can only escalate open or under-review disputes".into()));
    }

    let dispute = db::disputes::resolve_dispute(
        &state.db,
        dispute_id,
        user_id,
        &DisputeStatus::Escalated,
        "Escalated by dispute owner",
    )
    .await?;

    Ok(Json(dispute))
}

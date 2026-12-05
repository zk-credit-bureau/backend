use axum::{
    extract::{Path, Query, State},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::auth::AuthUser;
use crate::db;
use crate::error::AppError;
use crate::models::{PaginatedResponse, PaginationParams, ProofResult, ProofStatus};
use crate::services::proof::{ProofGenerationService, CircuitConfig};
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/proofs/circuits", get(list_circuits))
        .route("/proofs/request", post(create_proof_request))
        .route("/proofs", get(list_proof_requests))
        .route("/proofs/:id", get(get_proof_request))
        .route("/proofs/:id/retry", post(retry_proof_request))
        .route("/proofs/:id/result", get(get_proof_result))
}

async fn list_circuits() -> Json<Vec<CircuitInfo>> {
    let circuits = ProofGenerationService::available_circuits();
    let infos = circuits
        .into_iter()
        .map(|c| CircuitInfo {
            circuit_id: c.circuit_id,
            name: c.name,
            min_inputs: c.min_inputs,
            max_inputs: c.max_inputs,
            supported_tiers: c.supported_tiers,
        })
        .collect();
    Json(infos)
}

#[derive(Serialize)]
struct CircuitInfo {
    circuit_id: String,
    name: String,
    min_inputs: usize,
    max_inputs: usize,
    supported_tiers: Vec<String>,
}

#[derive(Deserialize)]
struct CreateProofRequestBody {
    circuit_id: String,
    credit_report_id: String,
}

async fn create_proof_request(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Json(body): Json<CreateProofRequestBody>,
) -> Result<Json<crate::models::ProofRequest>, AppError> {
    let user_id = claims.sub.parse::<Uuid>()
        .map_err(|_| AppError::BadRequest("Invalid user ID".into()))?;

    let report_id = body.credit_report_id.parse::<Uuid>()
        .map_err(|_| AppError::BadRequest("Invalid credit report ID".into()))?;

    let report = db::credit_reports::get_credit_report(&state.db, report_id).await?;

    if report.user_id != claims.sub {
        return Err(AppError::Unauthorized("Cannot create proof for another user's report".into()));
    }

    let service = ProofGenerationService::new(state.db.clone());
    let request = service.create_request(user_id, &body.circuit_id, &report).await?;

    let request_id = request.id.parse::<Uuid>()
        .map_err(|_| AppError::InternalError("Invalid request ID".into()))?;

    tokio::spawn({
        let service = ProofGenerationService::new(state.db.clone());
        async move {
            if let Err(e) = service.process_request(request_id).await {
                tracing::error!(request_id = %request_id, error = %e, "Background proof generation failed");
            }
        }
    });

    Ok(Json(request))
}

async fn get_proof_request(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(id): Path<String>,
) -> Result<Json<crate::models::ProofRequest>, AppError> {
    let request_id = id.parse::<Uuid>()
        .map_err(|_| AppError::BadRequest("Invalid proof request ID".into()))?;

    let request = db::proof_requests::get_proof_request(&state.db, request_id).await?;

    if request.user_id != claims.sub && !claims.is_admin() {
        return Err(AppError::Unauthorized("Cannot access another user's proof request".into()));
    }

    Ok(Json(request))
}

async fn list_proof_requests(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Query(pagination): Query<PaginationParams>,
) -> Result<Json<PaginatedResponse<crate::models::ProofRequest>>, AppError> {
    let user_id = claims.sub.parse::<Uuid>()
        .map_err(|_| AppError::BadRequest("Invalid user ID".into()))?;

    let (requests, total) = db::proof_requests::list_user_proof_requests(
        &state.db,
        user_id,
        pagination.offset() as i64,
        pagination.per_page() as i64,
    )
    .await?;

    Ok(Json(PaginatedResponse::new(
        requests,
        pagination.page(),
        pagination.per_page(),
        total as u64,
    )))
}

async fn retry_proof_request(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(id): Path<String>,
) -> Result<Json<crate::models::ProofRequest>, AppError> {
    let request_id = id.parse::<Uuid>()
        .map_err(|_| AppError::BadRequest("Invalid proof request ID".into()))?;

    let existing = db::proof_requests::get_proof_request(&state.db, request_id).await?;
    if existing.user_id != claims.sub && !claims.is_admin() {
        return Err(AppError::Unauthorized("Cannot retry another user's proof request".into()));
    }

    let service = ProofGenerationService::new(state.db.clone());
    let updated = service.retry_request(request_id).await?;

    tokio::spawn({
        let service = ProofGenerationService::new(state.db.clone());
        async move {
            if let Err(e) = service.process_request(request_id).await {
                tracing::error!(request_id = %request_id, error = %e, "Background proof retry failed");
            }
        }
    });

    Ok(Json(updated))
}

async fn get_proof_result(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(id): Path<String>,
) -> Result<Json<ProofResult>, AppError> {
    let request_id = id.parse::<Uuid>()
        .map_err(|_| AppError::BadRequest("Invalid proof request ID".into()))?;

    let request = db::proof_requests::get_proof_request(&state.db, request_id).await?;

    if request.user_id != claims.sub && !claims.is_admin() {
        return Err(AppError::Unauthorized("Cannot access another user's proof".into()));
    }

    let vk_hash = request.proof_data.as_ref().and_then(|pd| {
        serde_json::from_str::<serde_json::Value>(pd)
            .ok()
            .and_then(|v| v.get("verification_key_hash").and_then(|h| h.as_str().map(String::from)))
    });

    Ok(Json(ProofResult {
        request_id: request.id,
        status: request.status,
        proof_data: request.proof_data,
        public_inputs: request.public_inputs,
        verification_key_hash: vk_hash,
        generated_at: request.completed_at,
    }))
}

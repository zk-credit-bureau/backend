use axum::{
    extract::{Path, Query, State},
    routing::{get, post},
    Json, Router,
};
use uuid::Uuid;

use crate::auth::AuthUser;
use crate::db;
use crate::error::AppError;
use crate::models::{CreditTier, PaginatedResponse, PaginationParams, ScoreSummary};
use crate::services::ingestion::IngestionService;
use crate::services::scoring;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/credit/ingest", post(trigger_ingestion))
        .route("/credit/score", get(get_score_summary))
        .route("/credit/score/history", get(get_score_history))
        .route("/credit/reports", get(list_reports))
        .route("/credit/report/:id", get(get_report))
}

async fn trigger_ingestion(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
) -> Result<Json<IngestionResponse>, AppError> {
    let user_id = claims.sub.parse::<Uuid>()
        .map_err(|_| AppError::BadRequest("Invalid user ID".into()))?;

    let ingestion = IngestionService::new(state.db.clone());
    let result = ingestion.ingest_for_user(user_id).await?;

    let data_sources_json = serde_json::to_value(&result.contributions)
        .map_err(|e| AppError::InternalError(e.to_string()))?;
    let signals_json = serde_json::to_value(&result.signals)
        .map_err(|e| AppError::InternalError(e.to_string()))?;

    let expires_at = chrono::Utc::now() + chrono::Duration::days(30);

    let report = db::credit_reports::create_credit_report(
        &state.db,
        user_id,
        &data_sources_json,
        &signals_json,
        result.computed_score as i32,
        result.confidence,
        expires_at,
    )
    .await?;

    let previous = db::credit_reports::get_score_history(&state.db, user_id, 2).await?;
    let previous_score = previous.get(1).map(|(_, s)| *s);

    if let Some(prev) = previous_score {
        let change = result.computed_score as i32 - prev as i32;
        if change != 0 {
            let notifier = crate::services::notification::NotificationService::new(state.db.clone());
            let _ = notifier.notify_score_updated(user_id, result.computed_score, change).await;
        }
    }

    let tier = CreditTier::from_score(result.computed_score);

    Ok(Json(IngestionResponse {
        report_id: report.id,
        computed_score: result.computed_score,
        tier: format!("{tier:?}"),
        confidence: result.confidence,
        sources_used: result.contributions.len(),
    }))
}

#[derive(serde::Serialize)]
struct IngestionResponse {
    report_id: String,
    computed_score: u32,
    tier: String,
    confidence: f64,
    sources_used: usize,
}

async fn get_score_summary(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
) -> Result<Json<ScoreSummary>, AppError> {
    let user_id = claims.sub.parse::<Uuid>()
        .map_err(|_| AppError::BadRequest("Invalid user ID".into()))?;

    let latest = db::credit_reports::get_latest_report(&state.db, user_id)
        .await?
        .ok_or_else(|| AppError::NotFound("No credit report found. Trigger ingestion first.".into()))?;

    let history = db::credit_reports::get_score_history(&state.db, user_id, 2).await?;
    let previous_score = history.get(1).map(|(_, s)| *s);

    let summary = scoring::build_score_summary(
        latest.computed_score,
        previous_score,
        latest.confidence,
        latest.generated_at,
    );

    Ok(Json(summary))
}

#[derive(serde::Deserialize)]
struct HistoryQuery {
    limit: Option<i64>,
}

async fn get_score_history(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Query(query): Query<HistoryQuery>,
) -> Result<Json<Vec<ScoreHistoryPoint>>, AppError> {
    let user_id = claims.sub.parse::<Uuid>()
        .map_err(|_| AppError::BadRequest("Invalid user ID".into()))?;

    let limit = query.limit.unwrap_or(30).min(100);
    let history = db::credit_reports::get_score_history(&state.db, user_id, limit).await?;

    let points: Vec<ScoreHistoryPoint> = history
        .into_iter()
        .map(|(timestamp, score)| ScoreHistoryPoint { timestamp, score })
        .collect();

    Ok(Json(points))
}

#[derive(serde::Serialize)]
struct ScoreHistoryPoint {
    timestamp: i64,
    score: u32,
}

async fn list_reports(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Query(pagination): Query<PaginationParams>,
) -> Result<Json<PaginatedResponse<crate::models::CreditReport>>, AppError> {
    let user_id = claims.sub.parse::<Uuid>()
        .map_err(|_| AppError::BadRequest("Invalid user ID".into()))?;

    let (reports, total) = db::credit_reports::list_user_reports(
        &state.db,
        user_id,
        pagination.offset() as i64,
        pagination.per_page() as i64,
    )
    .await?;

    Ok(Json(PaginatedResponse::new(
        reports,
        pagination.page(),
        pagination.per_page(),
        total as u64,
    )))
}

async fn get_report(
    State(state): State<AppState>,
    AuthUser(_claims): AuthUser,
    Path(id): Path<String>,
) -> Result<Json<crate::models::CreditReport>, AppError> {
    let report_id = id.parse::<Uuid>()
        .map_err(|_| AppError::BadRequest("Invalid report ID".into()))?;

    let report = db::credit_reports::get_credit_report(&state.db, report_id).await?;
    Ok(Json(report))
}

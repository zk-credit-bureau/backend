use axum::{extract::State, routing::get, Json, Router};
use serde::Serialize;

use crate::analytics::aggregator::{PlatformOverview, PoolAnalytics, ProofAnalytics};
use crate::error::AppError;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/analytics/overview", get(platform_overview))
        .route("/analytics/pools", get(pool_analytics))
        .route("/analytics/proofs", get(proof_analytics))
        .route("/analytics/scores", get(score_distribution))
}

async fn platform_overview(
    State(state): State<AppState>,
) -> Result<Json<PlatformOverview>, AppError> {
    let aggregator = state.analytics_aggregator();
    let overview = aggregator
        .platform_overview()
        .await
        .map_err(|e| AppError::InternalError(e))?;
    Ok(Json(overview))
}

async fn pool_analytics(
    State(state): State<AppState>,
) -> Result<Json<Vec<PoolAnalytics>>, AppError> {
    let aggregator = state.analytics_aggregator();
    let analytics = aggregator
        .pool_analytics()
        .await
        .map_err(|e| AppError::InternalError(e))?;
    Ok(Json(analytics))
}

async fn proof_analytics(
    State(state): State<AppState>,
) -> Result<Json<ProofAnalytics>, AppError> {
    let aggregator = state.analytics_aggregator();
    let analytics = aggregator
        .proof_analytics()
        .await
        .map_err(|e| AppError::InternalError(e))?;
    Ok(Json(analytics))
}

async fn score_distribution(
    State(state): State<AppState>,
) -> Result<Json<ScoreDistribution>, AppError> {
    let distribution = sqlx::query_as!(
        TierCount,
        r#"
        SELECT
            tier as "tier!",
            COUNT(*) as "count!"
        FROM (
            SELECT DISTINCT ON (user_id)
                CASE
                    WHEN computed_score >= 720 THEN 'prime'
                    WHEN computed_score >= 660 THEN 'near_prime'
                    WHEN computed_score >= 580 THEN 'subprime'
                    WHEN computed_score >= 300 THEN 'deep_subprime'
                    ELSE 'unscored'
                END as tier
            FROM credit_reports
            ORDER BY user_id, generated_at DESC
        ) latest
        GROUP BY tier
        ORDER BY
            CASE tier
                WHEN 'prime' THEN 1
                WHEN 'near_prime' THEN 2
                WHEN 'subprime' THEN 3
                WHEN 'deep_subprime' THEN 4
                ELSE 5
            END
        "#,
    )
    .fetch_all(&state.db)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?;

    let total: i64 = distribution.iter().map(|t| t.count).sum();

    Ok(Json(ScoreDistribution {
        tiers: distribution,
        total_scored_users: total,
    }))
}

#[derive(Debug, Serialize)]
struct ScoreDistribution {
    tiers: Vec<TierCount>,
    total_scored_users: i64,
}

#[derive(Debug, Serialize)]
struct TierCount {
    tier: String,
    count: i64,
}

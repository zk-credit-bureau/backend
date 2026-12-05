use sqlx::PgPool;
use uuid::Uuid;

use crate::error::AppError;
use crate::models::CreditReport;

pub async fn create_credit_report(
    pool: &PgPool,
    user_id: Uuid,
    data_sources: &serde_json::Value,
    raw_signals: &serde_json::Value,
    computed_score: i32,
    confidence: f64,
    expires_at: chrono::DateTime<chrono::Utc>,
) -> Result<CreditReport, AppError> {
    let id = Uuid::new_v4();
    let now = chrono::Utc::now();

    let row = sqlx::query_as!(
        CreditReportRow,
        r#"
        INSERT INTO credit_reports (id, user_id, data_sources, raw_signals, computed_score, confidence, generated_at, expires_at)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        RETURNING id, user_id, data_sources, raw_signals, computed_score, confidence, generated_at, expires_at
        "#,
        id,
        user_id,
        data_sources,
        raw_signals,
        computed_score,
        confidence,
        now,
        expires_at,
    )
    .fetch_one(pool)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?;

    Ok(row.into_credit_report())
}

pub async fn get_credit_report(pool: &PgPool, id: Uuid) -> Result<CreditReport, AppError> {
    let row = sqlx::query_as!(
        CreditReportRow,
        "SELECT id, user_id, data_sources, raw_signals, computed_score, confidence, generated_at, expires_at FROM credit_reports WHERE id = $1",
        id,
    )
    .fetch_optional(pool)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?
    .ok_or_else(|| AppError::NotFound("Credit report not found".into()))?;

    Ok(row.into_credit_report())
}

pub async fn get_latest_report(pool: &PgPool, user_id: Uuid) -> Result<Option<CreditReport>, AppError> {
    let row = sqlx::query_as!(
        CreditReportRow,
        "SELECT id, user_id, data_sources, raw_signals, computed_score, confidence, generated_at, expires_at FROM credit_reports WHERE user_id = $1 ORDER BY generated_at DESC LIMIT 1",
        user_id,
    )
    .fetch_optional(pool)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?;

    Ok(row.map(|r| r.into_credit_report()))
}

pub async fn list_user_reports(pool: &PgPool, user_id: Uuid, offset: i64, limit: i64) -> Result<(Vec<CreditReport>, i64), AppError> {
    let count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM credit_reports WHERE user_id = $1",
        user_id,
    )
    .fetch_one(pool)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?
    .unwrap_or(0);

    let rows = sqlx::query_as!(
        CreditReportRow,
        "SELECT id, user_id, data_sources, raw_signals, computed_score, confidence, generated_at, expires_at FROM credit_reports WHERE user_id = $1 ORDER BY generated_at DESC LIMIT $2 OFFSET $3",
        user_id,
        limit,
        offset,
    )
    .fetch_all(pool)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?;

    Ok((rows.into_iter().map(|r| r.into_credit_report()).collect(), count))
}

pub async fn get_score_history(pool: &PgPool, user_id: Uuid, limit: i64) -> Result<Vec<(i64, u32)>, AppError> {
    let rows = sqlx::query!(
        "SELECT generated_at, computed_score FROM credit_reports WHERE user_id = $1 ORDER BY generated_at DESC LIMIT $2",
        user_id,
        limit,
    )
    .fetch_all(pool)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?;

    Ok(rows.into_iter().map(|r| (r.generated_at.timestamp(), r.computed_score as u32)).collect())
}

struct CreditReportRow {
    id: Uuid,
    user_id: Uuid,
    data_sources: serde_json::Value,
    raw_signals: serde_json::Value,
    computed_score: i32,
    confidence: f64,
    generated_at: chrono::DateTime<chrono::Utc>,
    expires_at: chrono::DateTime<chrono::Utc>,
}

impl CreditReportRow {
    fn into_credit_report(self) -> CreditReport {
        CreditReport {
            id: self.id.to_string(),
            user_id: self.user_id.to_string(),
            data_sources: serde_json::from_value(self.data_sources).unwrap_or_default(),
            raw_signals: serde_json::from_value(self.raw_signals).unwrap_or_default(),
            computed_score: self.computed_score as u32,
            confidence: self.confidence,
            generated_at: self.generated_at.timestamp(),
            expires_at: self.expires_at.timestamp(),
        }
    }
}

use sqlx::PgPool;
use uuid::Uuid;

use crate::error::AppError;
use crate::models::{Dispute, DisputeReason, DisputeStatus};

pub async fn create_dispute(
    db: &PgPool,
    challenger_id: Uuid,
    subject_id: Uuid,
    attestation_id: Option<Uuid>,
    reason: &DisputeReason,
    description: &str,
    evidence_hash: Option<&str>,
) -> Result<Dispute, AppError> {
    let id = Uuid::new_v4();
    let now = chrono::Utc::now();
    let reason_str = reason_to_str(reason);

    let row = sqlx::query_as!(
        DisputeRow,
        r#"
        INSERT INTO disputes (id, challenger_id, subject_id, attestation_id, reason, description, evidence_hash, status, filed_at)
        VALUES ($1, $2, $3, $4, $5, $6, $7, 'open', $8)
        RETURNING id, challenger_id, subject_id, attestation_id, reason, description, evidence_hash, status, resolution_note, resolved_by, filed_at, resolved_at
        "#,
        id,
        challenger_id,
        subject_id,
        attestation_id,
        reason_str,
        description,
        evidence_hash,
        now,
    )
    .fetch_one(db)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?;

    Ok(row.into_dispute())
}

pub async fn get_dispute(db: &PgPool, id: Uuid) -> Result<Dispute, AppError> {
    let row = sqlx::query_as!(
        DisputeRow,
        "SELECT id, challenger_id, subject_id, attestation_id, reason, description, evidence_hash, status, resolution_note, resolved_by, filed_at, resolved_at FROM disputes WHERE id = $1",
        id,
    )
    .fetch_optional(db)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?
    .ok_or_else(|| AppError::NotFound("Dispute not found".into()))?;

    Ok(row.into_dispute())
}

pub async fn list_disputes(
    db: &PgPool,
    status_filter: Option<&str>,
    offset: i64,
    limit: i64,
) -> Result<(Vec<Dispute>, i64), AppError> {
    let (count, rows) = if let Some(status) = status_filter {
        let c: i64 = sqlx::query_scalar!(
            "SELECT COUNT(*) FROM disputes WHERE status = $1",
            status,
        )
        .fetch_one(db)
        .await
        .map_err(|e| AppError::InternalError(e.to_string()))?
        .unwrap_or(0);

        let r = sqlx::query_as!(
            DisputeRow,
            "SELECT id, challenger_id, subject_id, attestation_id, reason, description, evidence_hash, status, resolution_note, resolved_by, filed_at, resolved_at FROM disputes WHERE status = $1 ORDER BY filed_at DESC LIMIT $2 OFFSET $3",
            status,
            limit,
            offset,
        )
        .fetch_all(db)
        .await
        .map_err(|e| AppError::InternalError(e.to_string()))?;

        (c, r)
    } else {
        let c: i64 = sqlx::query_scalar!("SELECT COUNT(*) FROM disputes")
            .fetch_one(db)
            .await
            .map_err(|e| AppError::InternalError(e.to_string()))?
            .unwrap_or(0);

        let r = sqlx::query_as!(
            DisputeRow,
            "SELECT id, challenger_id, subject_id, attestation_id, reason, description, evidence_hash, status, resolution_note, resolved_by, filed_at, resolved_at FROM disputes ORDER BY filed_at DESC LIMIT $1 OFFSET $2",
            limit,
            offset,
        )
        .fetch_all(db)
        .await
        .map_err(|e| AppError::InternalError(e.to_string()))?;

        (c, r)
    };

    Ok((rows.into_iter().map(|r| r.into_dispute()).collect(), count))
}

pub async fn resolve_dispute(
    db: &PgPool,
    id: Uuid,
    resolved_by: Uuid,
    status: &DisputeStatus,
    resolution_note: &str,
) -> Result<Dispute, AppError> {
    let status_str = status_to_str(status);
    let now = chrono::Utc::now();

    let row = sqlx::query_as!(
        DisputeRow,
        r#"
        UPDATE disputes SET status = $1, resolution_note = $2, resolved_by = $3, resolved_at = $4
        WHERE id = $5
        RETURNING id, challenger_id, subject_id, attestation_id, reason, description, evidence_hash, status, resolution_note, resolved_by, filed_at, resolved_at
        "#,
        status_str,
        resolution_note,
        resolved_by,
        now,
        id,
    )
    .fetch_optional(db)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?
    .ok_or_else(|| AppError::NotFound("Dispute not found".into()))?;

    Ok(row.into_dispute())
}

fn reason_to_str(r: &DisputeReason) -> &'static str {
    match r {
        DisputeReason::FraudulentProof => "fraudulent_proof",
        DisputeReason::IncorrectScore => "incorrect_score",
        DisputeReason::StaleData => "stale_data",
        DisputeReason::IdentityTheft => "identity_theft",
        DisputeReason::DataSourceError => "data_source_error",
        DisputeReason::Other => "other",
    }
}

fn str_to_reason(s: &str) -> DisputeReason {
    match s {
        "fraudulent_proof" => DisputeReason::FraudulentProof,
        "incorrect_score" => DisputeReason::IncorrectScore,
        "stale_data" => DisputeReason::StaleData,
        "identity_theft" => DisputeReason::IdentityTheft,
        "data_source_error" => DisputeReason::DataSourceError,
        _ => DisputeReason::Other,
    }
}

fn status_to_str(s: &DisputeStatus) -> &'static str {
    match s {
        DisputeStatus::Open => "open",
        DisputeStatus::UnderReview => "under_review",
        DisputeStatus::Resolved => "resolved",
        DisputeStatus::Rejected => "rejected",
        DisputeStatus::Escalated => "escalated",
    }
}

fn str_to_status(s: &str) -> DisputeStatus {
    match s {
        "open" => DisputeStatus::Open,
        "under_review" => DisputeStatus::UnderReview,
        "resolved" => DisputeStatus::Resolved,
        "rejected" => DisputeStatus::Rejected,
        "escalated" => DisputeStatus::Escalated,
        _ => DisputeStatus::Open,
    }
}

struct DisputeRow {
    id: Uuid,
    challenger_id: Uuid,
    subject_id: Uuid,
    attestation_id: Option<Uuid>,
    reason: String,
    description: String,
    evidence_hash: Option<String>,
    status: String,
    resolution_note: Option<String>,
    resolved_by: Option<Uuid>,
    filed_at: chrono::DateTime<chrono::Utc>,
    resolved_at: Option<chrono::DateTime<chrono::Utc>>,
}

impl DisputeRow {
    fn into_dispute(self) -> Dispute {
        Dispute {
            id: self.id.to_string(),
            challenger_id: self.challenger_id.to_string(),
            subject_id: self.subject_id.to_string(),
            attestation_id: self.attestation_id.map(|a| a.to_string()),
            reason: str_to_reason(&self.reason),
            description: self.description,
            evidence_hash: self.evidence_hash,
            status: str_to_status(&self.status),
            resolution_note: self.resolution_note,
            resolved_by: self.resolved_by.map(|r| r.to_string()),
            filed_at: self.filed_at.timestamp(),
            resolved_at: self.resolved_at.map(|t| t.timestamp()),
        }
    }
}

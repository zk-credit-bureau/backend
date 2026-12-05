use sqlx::PgPool;
use uuid::Uuid;

use crate::error::AppError;
use crate::models::{Notification, NotificationKind};

pub async fn create_notification(
    pool: &PgPool,
    user_id: Uuid,
    kind: &NotificationKind,
    title: &str,
    body: &str,
    action_url: Option<&str>,
) -> Result<Notification, AppError> {
    let id = Uuid::new_v4();
    let kind_str = kind_to_str(kind);
    let now = chrono::Utc::now();

    let row = sqlx::query_as!(
        NotificationRow,
        r#"
        INSERT INTO notifications (id, user_id, kind, title, body, action_url, created_at)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        RETURNING id, user_id, kind, title, body, read, action_url, created_at
        "#,
        id,
        user_id,
        kind_str,
        title,
        body,
        action_url,
        now,
    )
    .fetch_one(pool)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?;

    Ok(row.into_notification())
}

pub async fn list_user_notifications(
    pool: &PgPool,
    user_id: Uuid,
    unread_only: bool,
    offset: i64,
    limit: i64,
) -> Result<(Vec<Notification>, i64), AppError> {
    let (count, rows) = if unread_only {
        let c: i64 = sqlx::query_scalar!(
            "SELECT COUNT(*) FROM notifications WHERE user_id = $1 AND read = false",
            user_id,
        )
        .fetch_one(pool)
        .await
        .map_err(|e| AppError::InternalError(e.to_string()))?
        .unwrap_or(0);

        let r = sqlx::query_as!(
            NotificationRow,
            "SELECT id, user_id, kind, title, body, read, action_url, created_at FROM notifications WHERE user_id = $1 AND read = false ORDER BY created_at DESC LIMIT $2 OFFSET $3",
            user_id,
            limit,
            offset,
        )
        .fetch_all(pool)
        .await
        .map_err(|e| AppError::InternalError(e.to_string()))?;

        (c, r)
    } else {
        let c: i64 = sqlx::query_scalar!(
            "SELECT COUNT(*) FROM notifications WHERE user_id = $1",
            user_id,
        )
        .fetch_one(pool)
        .await
        .map_err(|e| AppError::InternalError(e.to_string()))?
        .unwrap_or(0);

        let r = sqlx::query_as!(
            NotificationRow,
            "SELECT id, user_id, kind, title, body, read, action_url, created_at FROM notifications WHERE user_id = $1 ORDER BY created_at DESC LIMIT $2 OFFSET $3",
            user_id,
            limit,
            offset,
        )
        .fetch_all(pool)
        .await
        .map_err(|e| AppError::InternalError(e.to_string()))?;

        (c, r)
    };

    Ok((rows.into_iter().map(|r| r.into_notification()).collect(), count))
}

pub async fn mark_read(pool: &PgPool, id: Uuid, user_id: Uuid) -> Result<(), AppError> {
    let result = sqlx::query!(
        "UPDATE notifications SET read = true WHERE id = $1 AND user_id = $2",
        id,
        user_id,
    )
    .execute(pool)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("Notification not found".into()));
    }

    Ok(())
}

pub async fn mark_all_read(pool: &PgPool, user_id: Uuid) -> Result<u64, AppError> {
    let result = sqlx::query!(
        "UPDATE notifications SET read = true WHERE user_id = $1 AND read = false",
        user_id,
    )
    .execute(pool)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?;

    Ok(result.rows_affected())
}

pub async fn unread_count(pool: &PgPool, user_id: Uuid) -> Result<i64, AppError> {
    let count = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM notifications WHERE user_id = $1 AND read = false",
        user_id,
    )
    .fetch_one(pool)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?
    .unwrap_or(0);

    Ok(count)
}

fn kind_to_str(kind: &NotificationKind) -> &'static str {
    match kind {
        NotificationKind::AttestationIssued => "attestation_issued",
        NotificationKind::AttestationExpiring => "attestation_expiring",
        NotificationKind::AttestationRevoked => "attestation_revoked",
        NotificationKind::ProofCompleted => "proof_completed",
        NotificationKind::ProofFailed => "proof_failed",
        NotificationKind::CreditLineOpened => "credit_line_opened",
        NotificationKind::CreditLineAtRisk => "credit_line_at_risk",
        NotificationKind::LiquidationWarning => "liquidation_warning",
        NotificationKind::DisputeFiled => "dispute_filed",
        NotificationKind::DisputeResolved => "dispute_resolved",
        NotificationKind::ScoreUpdated => "score_updated",
        NotificationKind::SystemAnnouncement => "system_announcement",
    }
}

fn str_to_kind(s: &str) -> NotificationKind {
    match s {
        "attestation_issued" => NotificationKind::AttestationIssued,
        "attestation_expiring" => NotificationKind::AttestationExpiring,
        "attestation_revoked" => NotificationKind::AttestationRevoked,
        "proof_completed" => NotificationKind::ProofCompleted,
        "proof_failed" => NotificationKind::ProofFailed,
        "credit_line_opened" => NotificationKind::CreditLineOpened,
        "credit_line_at_risk" => NotificationKind::CreditLineAtRisk,
        "liquidation_warning" => NotificationKind::LiquidationWarning,
        "dispute_filed" => NotificationKind::DisputeFiled,
        "dispute_resolved" => NotificationKind::DisputeResolved,
        "score_updated" => NotificationKind::ScoreUpdated,
        _ => NotificationKind::SystemAnnouncement,
    }
}

struct NotificationRow {
    id: Uuid,
    user_id: Uuid,
    kind: String,
    title: String,
    body: String,
    read: bool,
    action_url: Option<String>,
    created_at: chrono::DateTime<chrono::Utc>,
}

impl NotificationRow {
    fn into_notification(self) -> Notification {
        Notification {
            id: self.id.to_string(),
            user_id: self.user_id.to_string(),
            kind: str_to_kind(&self.kind),
            title: self.title,
            body: self.body,
            read: self.read,
            action_url: self.action_url,
            created_at: self.created_at.timestamp(),
        }
    }
}

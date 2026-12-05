use sqlx::PgPool;

pub struct CleanupJob {
    db: PgPool,
    stale_proof_days: i64,
    stale_notification_days: i64,
    stale_challenge_minutes: i64,
}

impl CleanupJob {
    pub fn new(db: PgPool) -> Self {
        Self {
            db,
            stale_proof_days: 30,
            stale_notification_days: 90,
            stale_challenge_minutes: 15,
        }
    }

    pub async fn run(&self) -> Result<(), super::runner::JobError> {
        let mut total_cleaned = 0u64;

        total_cleaned += self.cleanup_failed_proofs().await.unwrap_or(0);
        total_cleaned += self.cleanup_old_notifications().await.unwrap_or(0);
        total_cleaned += self.cleanup_expired_challenges().await.unwrap_or(0);
        total_cleaned += self.cleanup_orphaned_transactions().await.unwrap_or(0);

        if total_cleaned > 0 {
            tracing::info!(total_cleaned, "Cleanup job completed");
        }

        Ok(())
    }

    async fn cleanup_failed_proofs(&self) -> Result<u64, String> {
        let result = sqlx::query!(
            r#"
            DELETE FROM proof_requests
            WHERE status = 'failed'
              AND created_at < NOW() - $1::interval
            "#,
            format!("{} days", self.stale_proof_days),
        )
        .execute(&self.db)
        .await
        .map_err(|e| e.to_string())?;

        let count = result.rows_affected();
        if count > 0 {
            tracing::debug!(count, "Cleaned up stale failed proof requests");
        }
        Ok(count)
    }

    async fn cleanup_old_notifications(&self) -> Result<u64, String> {
        let result = sqlx::query!(
            r#"
            DELETE FROM notifications
            WHERE read = true
              AND created_at < NOW() - $1::interval
            "#,
            format!("{} days", self.stale_notification_days),
        )
        .execute(&self.db)
        .await
        .map_err(|e| e.to_string())?;

        let count = result.rows_affected();
        if count > 0 {
            tracing::debug!(count, "Cleaned up old read notifications");
        }
        Ok(count)
    }

    async fn cleanup_expired_challenges(&self) -> Result<u64, String> {
        let result = sqlx::query!(
            r#"
            DELETE FROM auth_challenges
            WHERE created_at < NOW() - $1::interval
            "#,
            format!("{} minutes", self.stale_challenge_minutes),
        )
        .execute(&self.db)
        .await
        .map_err(|e| e.to_string())?;

        let count = result.rows_affected();
        if count > 0 {
            tracing::debug!(count, "Cleaned up expired auth challenges");
        }
        Ok(count)
    }

    async fn cleanup_orphaned_transactions(&self) -> Result<u64, String> {
        let result = sqlx::query!(
            r#"
            DELETE FROM transactions
            WHERE status = 'pending'
              AND created_at < NOW() - INTERVAL '7 days'
            "#,
        )
        .execute(&self.db)
        .await
        .map_err(|e| e.to_string())?;

        let count = result.rows_affected();
        if count > 0 {
            tracing::debug!(count, "Cleaned up orphaned pending transactions");
        }
        Ok(count)
    }
}

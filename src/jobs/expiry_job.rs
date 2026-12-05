use sqlx::PgPool;

use crate::ws::broadcaster::{BroadcastEvent, BroadcastSender};

pub struct AttestationExpiryJob {
    db: PgPool,
    broadcaster: BroadcastSender,
    warning_threshold_hours: i64,
}

impl AttestationExpiryJob {
    pub fn new(db: PgPool, broadcaster: BroadcastSender) -> Self {
        Self {
            db,
            broadcaster,
            warning_threshold_hours: 48,
        }
    }

    pub fn with_warning_threshold(mut self, hours: i64) -> Self {
        self.warning_threshold_hours = hours;
        self
    }

    pub async fn run(&self) -> Result<(), super::runner::JobError> {
        self.check_expiring_soon().await?;
        self.check_already_expired().await?;
        Ok(())
    }

    async fn check_expiring_soon(&self) -> Result<(), super::runner::JobError> {
        let expiring = sqlx::query_as!(
            ExpiringAttestation,
            r#"
            SELECT a.id, a.user_id, a.tier, a.expires_at,
                   u.stellar_address
            FROM attestations a
            JOIN users u ON u.id = a.user_id
            WHERE a.expires_at > NOW()
              AND a.expires_at < NOW() + $1::interval
              AND a.expiry_warned = false
            ORDER BY a.expires_at ASC
            LIMIT 100
            "#,
            format!("{} hours", self.warning_threshold_hours),
        )
        .fetch_all(&self.db)
        .await
        .map_err(|e| super::runner::JobError {
            message: format!("Failed to query expiring attestations: {e}"),
            retryable: true,
        })?;

        for att in &expiring {
            let hours_remaining = (att.expires_at - chrono::Utc::now())
                .num_hours()
                .max(0);

            self.create_notification(
                att.user_id,
                "attestation_expiring",
                "Credit Attestation Expiring Soon",
                &format!(
                    "Your {} credit attestation expires in {} hours. Renew it to maintain your borrowing privileges.",
                    att.tier, hours_remaining
                ),
            )
            .await
            .ok();

            self.broadcaster.send(BroadcastEvent::UserNotification {
                user_id: att.user_id,
                notification_id: uuid::Uuid::new_v4(),
                kind: "attestation_expiring".to_string(),
                title: "Attestation Expiring Soon".to_string(),
                body: format!("{} tier expires in {}h", att.tier, hours_remaining),
            });

            self.mark_expiry_warned(att.id).await.ok();
        }

        if !expiring.is_empty() {
            tracing::info!(
                count = expiring.len(),
                "Sent expiry warnings for attestations"
            );
        }

        Ok(())
    }

    async fn check_already_expired(&self) -> Result<(), super::runner::JobError> {
        let expired = sqlx::query_as!(
            ExpiringAttestation,
            r#"
            SELECT a.id, a.user_id, a.tier, a.expires_at,
                   u.stellar_address
            FROM attestations a
            JOIN users u ON u.id = a.user_id
            WHERE a.expires_at <= NOW()
              AND a.status = 'active'
            LIMIT 100
            "#,
        )
        .fetch_all(&self.db)
        .await
        .map_err(|e| super::runner::JobError {
            message: format!("Failed to query expired attestations: {e}"),
            retryable: true,
        })?;

        for att in &expired {
            sqlx::query!(
                "UPDATE attestations SET status = 'expired' WHERE id = $1",
                att.id,
            )
            .execute(&self.db)
            .await
            .ok();

            self.create_notification(
                att.user_id,
                "attestation_expired",
                "Credit Attestation Expired",
                &format!(
                    "Your {} credit attestation has expired. Submit a new proof to restore your credit tier.",
                    att.tier
                ),
            )
            .await
            .ok();

            self.broadcaster.send(BroadcastEvent::AttestationChanged {
                subject: att.stellar_address.clone(),
                tier: att.tier.clone(),
                action: "expired".to_string(),
                tx_hash: None,
            });
        }

        if !expired.is_empty() {
            tracing::info!(count = expired.len(), "Marked attestations as expired");
        }

        Ok(())
    }

    async fn create_notification(
        &self,
        user_id: uuid::Uuid,
        kind: &str,
        title: &str,
        body: &str,
    ) -> Result<(), String> {
        sqlx::query!(
            r#"
            INSERT INTO notifications (id, user_id, kind, title, body, read, created_at)
            VALUES (gen_random_uuid(), $1, $2, $3, $4, false, NOW())
            "#,
            user_id,
            kind,
            title,
            body,
        )
        .execute(&self.db)
        .await
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    async fn mark_expiry_warned(&self, attestation_id: uuid::Uuid) -> Result<(), String> {
        sqlx::query!(
            "UPDATE attestations SET expiry_warned = true WHERE id = $1",
            attestation_id,
        )
        .execute(&self.db)
        .await
        .map_err(|e| e.to_string())?;
        Ok(())
    }
}

struct ExpiringAttestation {
    id: uuid::Uuid,
    user_id: uuid::Uuid,
    tier: String,
    expires_at: chrono::DateTime<chrono::Utc>,
    stellar_address: String,
}

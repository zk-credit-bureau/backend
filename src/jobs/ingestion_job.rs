use sqlx::PgPool;
use std::sync::Arc;

use crate::services::ingestion::CreditDataIngestionService;
use crate::services::scoring::ScoringService;
use crate::ws::broadcaster::{BroadcastEvent, BroadcastSender};

pub struct IngestionJob {
    db: PgPool,
    ingestion_service: Arc<CreditDataIngestionService>,
    scoring_service: Arc<ScoringService>,
    broadcaster: BroadcastSender,
}

impl IngestionJob {
    pub fn new(
        db: PgPool,
        ingestion_service: Arc<CreditDataIngestionService>,
        scoring_service: Arc<ScoringService>,
        broadcaster: BroadcastSender,
    ) -> Self {
        Self {
            db,
            ingestion_service,
            scoring_service,
            broadcaster,
        }
    }

    pub async fn run(&self) -> Result<(), super::runner::JobError> {
        let users_due = self
            .fetch_users_due_for_refresh()
            .await
            .map_err(|e| super::runner::JobError {
                message: format!("Failed to fetch users for ingestion: {e}"),
                retryable: true,
            })?;

        if users_due.is_empty() {
            return Ok(());
        }

        tracing::info!(count = users_due.len(), "Running scheduled credit data ingestion");

        for user in users_due {
            match self.ingest_for_user(&user).await {
                Ok(score_change) => {
                    if let Some((old, new, tier)) = score_change {
                        self.broadcaster.send(BroadcastEvent::CreditScoreChanged {
                            user_id: user.id,
                            new_score: new,
                            old_score: old,
                            tier,
                            factors_changed: vec!["scheduled_refresh".to_string()],
                        });
                    }
                    self.update_last_ingestion(user.id).await.ok();
                }
                Err(e) => {
                    tracing::warn!(
                        user_id = %user.id,
                        error = %e,
                        "Ingestion failed for user, skipping"
                    );
                }
            }
        }

        Ok(())
    }

    async fn fetch_users_due_for_refresh(&self) -> Result<Vec<IngestionUserRow>, String> {
        sqlx::query_as!(
            IngestionUserRow,
            r#"
            SELECT u.id, u.stellar_address
            FROM users u
            LEFT JOIN credit_reports cr ON cr.user_id = u.id
                AND cr.generated_at = (
                    SELECT MAX(generated_at) FROM credit_reports WHERE user_id = u.id
                )
            WHERE cr.generated_at IS NULL
               OR cr.generated_at < NOW() - INTERVAL '24 hours'
            ORDER BY COALESCE(cr.generated_at, '1970-01-01'::timestamp) ASC
            LIMIT 50
            "#
        )
        .fetch_all(&self.db)
        .await
        .map_err(|e| e.to_string())
    }

    async fn ingest_for_user(
        &self,
        user: &IngestionUserRow,
    ) -> Result<Option<(u32, u32, String)>, String> {
        let raw_data = self
            .ingestion_service
            .fetch_all_sources(&user.stellar_address)
            .await
            .map_err(|e| format!("Data fetch failed: {e}"))?;

        let old_score = self
            .get_current_score(user.id)
            .await
            .unwrap_or(0);

        let new_score = self
            .scoring_service
            .compute_score(&raw_data)
            .map_err(|e| format!("Scoring failed: {e}"))?;

        let tier = score_to_tier(new_score).to_string();

        self.store_credit_report(user.id, new_score, &tier)
            .await
            .map_err(|e| format!("Failed to store report: {e}"))?;

        if new_score != old_score {
            Ok(Some((old_score, new_score, tier)))
        } else {
            Ok(None)
        }
    }

    async fn get_current_score(&self, user_id: uuid::Uuid) -> Result<u32, String> {
        let row = sqlx::query_scalar!(
            r#"
            SELECT computed_score
            FROM credit_reports
            WHERE user_id = $1
            ORDER BY generated_at DESC
            LIMIT 1
            "#,
            user_id,
        )
        .fetch_optional(&self.db)
        .await
        .map_err(|e| e.to_string())?;

        Ok(row.flatten().unwrap_or(0) as u32)
    }

    async fn store_credit_report(
        &self,
        user_id: uuid::Uuid,
        score: u32,
        tier: &str,
    ) -> Result<(), String> {
        sqlx::query!(
            r#"
            INSERT INTO credit_reports (id, user_id, computed_score, tier, generated_at)
            VALUES (gen_random_uuid(), $1, $2, $3, NOW())
            "#,
            user_id,
            score as i32,
            tier,
        )
        .execute(&self.db)
        .await
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    async fn update_last_ingestion(&self, user_id: uuid::Uuid) -> Result<(), String> {
        sqlx::query!(
            "UPDATE users SET last_ingestion_at = NOW() WHERE id = $1",
            user_id,
        )
        .execute(&self.db)
        .await
        .map_err(|e| e.to_string())?;
        Ok(())
    }
}

fn score_to_tier(score: u32) -> &'static str {
    match score {
        720.. => "prime",
        660..=719 => "near_prime",
        580..=659 => "subprime",
        300..=579 => "deep_subprime",
        _ => "unscored",
    }
}

struct IngestionUserRow {
    id: uuid::Uuid,
    stellar_address: String,
}

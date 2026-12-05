use serde::Serialize;
use sqlx::PgPool;

#[derive(Debug, Clone, Copy)]
pub enum Granularity {
    Hourly,
    Daily,
    Weekly,
    Monthly,
}

impl Granularity {
    pub fn as_interval(&self) -> &'static str {
        match self {
            Granularity::Hourly => "1 hour",
            Granularity::Daily => "1 day",
            Granularity::Weekly => "7 days",
            Granularity::Monthly => "30 days",
        }
    }

    pub fn as_trunc(&self) -> &'static str {
        match self {
            Granularity::Hourly => "hour",
            Granularity::Daily => "day",
            Granularity::Weekly => "week",
            Granularity::Monthly => "month",
        }
    }
}

#[derive(Debug, Serialize)]
pub struct PlatformOverview {
    pub total_users: i64,
    pub total_attestations: i64,
    pub active_attestations: i64,
    pub total_proofs_generated: i64,
    pub total_value_locked: i64,
    pub total_borrowed: i64,
    pub active_pools: i64,
    pub active_disputes: i64,
    pub avg_credit_score: f64,
}

#[derive(Debug, Serialize)]
pub struct TimeSeriesPoint {
    pub timestamp: chrono::DateTime<chrono::Utc>,
    pub value: i64,
}

#[derive(Debug, Serialize)]
pub struct PoolAnalytics {
    pub pool_id: uuid::Uuid,
    pub pool_name: String,
    pub total_deposits: i64,
    pub total_borrows: i64,
    pub utilization_bps: i32,
    pub current_apy_bps: i32,
    pub total_interest_earned: i64,
    pub unique_depositors: i64,
    pub unique_borrowers: i64,
}

#[derive(Debug, Serialize)]
pub struct ProofAnalytics {
    pub total_requests: i64,
    pub completed: i64,
    pub failed: i64,
    pub pending: i64,
    pub avg_generation_time_ms: f64,
    pub success_rate: f64,
}

pub struct AnalyticsAggregator {
    db: PgPool,
}

impl AnalyticsAggregator {
    pub fn new(db: PgPool) -> Self {
        Self { db }
    }

    pub async fn platform_overview(&self) -> Result<PlatformOverview, String> {
        let users = self.count_query("SELECT COUNT(*) FROM users").await?;
        let total_att = self.count_query("SELECT COUNT(*) FROM attestations").await?;
        let active_att = self
            .count_query("SELECT COUNT(*) FROM attestations WHERE status = 'active'")
            .await?;
        let proofs = self.count_query("SELECT COUNT(*) FROM proof_requests WHERE status = 'completed'").await?;

        let pool_data = sqlx::query!(
            r#"
            SELECT
                COALESCE(SUM(total_deposits), 0) as "tvl!",
                COALESCE(SUM(total_borrows), 0) as "borrowed!",
                COUNT(*) as "pools!"
            FROM lending_pools WHERE active = true
            "#,
        )
        .fetch_one(&self.db)
        .await
        .map_err(|e| e.to_string())?;

        let disputes = self
            .count_query("SELECT COUNT(*) FROM disputes WHERE status = 'open'")
            .await?;

        let avg_score = sqlx::query_scalar!(
            r#"
            SELECT COALESCE(AVG(computed_score), 0) as "avg!"
            FROM (
                SELECT DISTINCT ON (user_id) computed_score
                FROM credit_reports
                ORDER BY user_id, generated_at DESC
            ) latest_scores
            "#,
        )
        .fetch_one(&self.db)
        .await
        .map_err(|e| e.to_string())?;

        Ok(PlatformOverview {
            total_users: users,
            total_attestations: total_att,
            active_attestations: active_att,
            total_proofs_generated: proofs,
            total_value_locked: pool_data.tvl,
            total_borrowed: pool_data.borrowed,
            active_pools: pool_data.pools,
            active_disputes: disputes,
            avg_credit_score: avg_score as f64,
        })
    }

    pub async fn pool_analytics(&self) -> Result<Vec<PoolAnalytics>, String> {
        sqlx::query_as!(
            PoolAnalytics,
            r#"
            SELECT
                p.id as pool_id,
                p.name as pool_name,
                COALESCE(p.total_deposits, 0) as "total_deposits!",
                COALESCE(p.total_borrows, 0) as "total_borrows!",
                COALESCE(p.utilization_bps, 0) as "utilization_bps!",
                COALESCE(p.current_apy_bps, 0) as "current_apy_bps!",
                COALESCE(p.total_interest_earned, 0) as "total_interest_earned!",
                (SELECT COUNT(DISTINCT user_id) FROM pool_positions WHERE pool_id = p.id AND type = 'deposit') as "unique_depositors!",
                (SELECT COUNT(DISTINCT user_id) FROM pool_positions WHERE pool_id = p.id AND type = 'borrow') as "unique_borrowers!"
            FROM lending_pools p
            WHERE p.active = true
            ORDER BY p.total_deposits DESC
            "#,
        )
        .fetch_all(&self.db)
        .await
        .map_err(|e| e.to_string())
    }

    pub async fn proof_analytics(&self) -> Result<ProofAnalytics, String> {
        let stats = sqlx::query!(
            r#"
            SELECT
                COUNT(*) as "total!",
                COUNT(*) FILTER (WHERE status = 'completed') as "completed!",
                COUNT(*) FILTER (WHERE status = 'failed') as "failed!",
                COUNT(*) FILTER (WHERE status = 'pending') as "pending!",
                COALESCE(
                    AVG(EXTRACT(MILLISECONDS FROM (completed_at - created_at)))
                    FILTER (WHERE status = 'completed'), 0
                ) as "avg_time!"
            FROM proof_requests
            "#,
        )
        .fetch_one(&self.db)
        .await
        .map_err(|e| e.to_string())?;

        let success_rate = if stats.total > 0 {
            stats.completed as f64 / stats.total as f64
        } else {
            0.0
        };

        Ok(ProofAnalytics {
            total_requests: stats.total,
            completed: stats.completed,
            failed: stats.failed,
            pending: stats.pending,
            avg_generation_time_ms: stats.avg_time as f64,
            success_rate,
        })
    }

    async fn count_query(&self, query: &str) -> Result<i64, String> {
        sqlx::query_scalar(query)
            .fetch_one(&self.db)
            .await
            .map(|v: Option<i64>| v.unwrap_or(0))
            .map_err(|e| e.to_string())
    }
}

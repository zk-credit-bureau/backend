use sqlx::PgPool;

use crate::ws::broadcaster::{BroadcastEvent, BroadcastSender};

pub struct PoolStatsJob {
    db: PgPool,
    broadcaster: BroadcastSender,
}

impl PoolStatsJob {
    pub fn new(db: PgPool, broadcaster: BroadcastSender) -> Self {
        Self { db, broadcaster }
    }

    pub async fn run(&self) -> Result<(), super::runner::JobError> {
        let pools = self.fetch_active_pools().await.map_err(|e| {
            super::runner::JobError {
                message: format!("Failed to fetch pools: {e}"),
                retryable: true,
            }
        })?;

        for pool in pools {
            let stats = self.compute_pool_stats(&pool).await;
            match stats {
                Ok(stats) => {
                    self.update_pool_stats(&pool.id, &stats).await.ok();
                    self.broadcaster.send(BroadcastEvent::PoolStatsUpdated {
                        pool_id: pool.id.to_string(),
                        total_deposits: stats.total_deposits.to_string(),
                        total_borrows: stats.total_borrows.to_string(),
                        utilization_bps: stats.utilization_bps,
                        apy_bps: stats.apy_bps,
                    });
                }
                Err(e) => {
                    tracing::warn!(pool_id = %pool.id, error = %e, "Failed to compute pool stats");
                }
            }
        }

        Ok(())
    }

    async fn fetch_active_pools(&self) -> Result<Vec<PoolRow>, String> {
        sqlx::query_as!(
            PoolRow,
            r#"
            SELECT id, name, base_rate_bps, optimal_utilization_bps, slope1_bps, slope2_bps
            FROM lending_pools
            WHERE active = true
            "#,
        )
        .fetch_all(&self.db)
        .await
        .map_err(|e| e.to_string())
    }

    async fn compute_pool_stats(&self, pool: &PoolRow) -> Result<ComputedStats, String> {
        let totals = sqlx::query_as!(
            PoolTotals,
            r#"
            SELECT
                COALESCE(SUM(CASE WHEN type = 'deposit' THEN amount ELSE 0 END), 0) as total_deposits,
                COALESCE(SUM(CASE WHEN type = 'borrow' THEN amount ELSE 0 END), 0) as total_borrows
            FROM pool_positions
            WHERE pool_id = $1 AND active = true
            "#,
            pool.id,
        )
        .fetch_one(&self.db)
        .await
        .map_err(|e| e.to_string())?;

        let total_deposits = totals.total_deposits.unwrap_or(0);
        let total_borrows = totals.total_borrows.unwrap_or(0);

        let utilization_bps = if total_deposits > 0 {
            ((total_borrows as f64 / total_deposits as f64) * 10000.0) as u32
        } else {
            0
        };

        let apy_bps = compute_interest_rate(
            utilization_bps,
            pool.base_rate_bps,
            pool.optimal_utilization_bps,
            pool.slope1_bps,
            pool.slope2_bps,
        );

        let active_lines = sqlx::query_scalar!(
            r#"
            SELECT COUNT(*) as "count!"
            FROM credit_lines
            WHERE pool_id = $1 AND is_active = true
            "#,
            pool.id,
        )
        .fetch_one(&self.db)
        .await
        .map_err(|e| e.to_string())?;

        Ok(ComputedStats {
            total_deposits,
            total_borrows,
            utilization_bps,
            apy_bps,
            active_credit_lines: active_lines as u32,
        })
    }

    async fn update_pool_stats(
        &self,
        pool_id: &uuid::Uuid,
        stats: &ComputedStats,
    ) -> Result<(), String> {
        sqlx::query!(
            r#"
            UPDATE lending_pools
            SET total_deposits = $2, total_borrows = $3,
                utilization_bps = $4, current_apy_bps = $5,
                active_credit_lines = $6, stats_updated_at = NOW()
            WHERE id = $1
            "#,
            pool_id,
            stats.total_deposits,
            stats.total_borrows,
            stats.utilization_bps as i32,
            stats.apy_bps as i32,
            stats.active_credit_lines as i32,
        )
        .execute(&self.db)
        .await
        .map_err(|e| e.to_string())?;
        Ok(())
    }
}

fn compute_interest_rate(
    utilization_bps: u32,
    base_rate_bps: i32,
    optimal_utilization_bps: i32,
    slope1_bps: i32,
    slope2_bps: i32,
) -> u32 {
    let util = utilization_bps as i64;
    let optimal = optimal_utilization_bps as i64;

    if util <= optimal {
        let rate = base_rate_bps as i64 + (slope1_bps as i64 * util / optimal.max(1));
        rate.max(0) as u32
    } else {
        let excess = util - optimal;
        let max_excess = 10000 - optimal;
        let rate = base_rate_bps as i64
            + slope1_bps as i64
            + (slope2_bps as i64 * excess / max_excess.max(1));
        rate.max(0) as u32
    }
}

struct PoolRow {
    id: uuid::Uuid,
    name: String,
    base_rate_bps: i32,
    optimal_utilization_bps: i32,
    slope1_bps: i32,
    slope2_bps: i32,
}

struct PoolTotals {
    total_deposits: Option<i64>,
    total_borrows: Option<i64>,
}

struct ComputedStats {
    total_deposits: i64,
    total_borrows: i64,
    utilization_bps: u32,
    apy_bps: u32,
    active_credit_lines: u32,
}

use sqlx::PgPool;
use std::sync::Arc;

use super::metrics::MetricsRegistry;
use crate::ws::hub::ConnectionHub;

pub struct MetricsCollector {
    db: PgPool,
    registry: MetricsRegistry,
    ws_hub: Arc<ConnectionHub>,
}

impl MetricsCollector {
    pub fn new(db: PgPool, registry: MetricsRegistry, ws_hub: Arc<ConnectionHub>) -> Self {
        Self {
            db,
            registry,
            ws_hub,
        }
    }

    pub async fn collect_all(&self) {
        self.collect_ws_metrics().await;
        self.collect_attestation_metrics().await;
        self.collect_pool_metrics().await;
        self.collect_proof_metrics().await;
        self.collect_user_metrics().await;
    }

    async fn collect_ws_metrics(&self) {
        let count = self.ws_hub.active_connection_count().await;
        self.registry
            .set_gauge("ws_active_connections", count as u64)
            .await;
    }

    async fn collect_attestation_metrics(&self) {
        if let Ok(active) = sqlx::query_scalar!(
            r#"SELECT COUNT(*) as "count!" FROM attestations WHERE status = 'active'"#,
        )
        .fetch_one(&self.db)
        .await
        {
            self.registry
                .set_gauge("attestations_active", active as u64)
                .await;
        }

        if let Ok(expired) = sqlx::query_scalar!(
            r#"SELECT COUNT(*) as "count!" FROM attestations WHERE status = 'expired'"#,
        )
        .fetch_one(&self.db)
        .await
        {
            self.registry
                .set_gauge("attestations_expired_total", expired as u64)
                .await;
        }
    }

    async fn collect_pool_metrics(&self) {
        if let Ok(row) = sqlx::query!(
            r#"
            SELECT
                COALESCE(SUM(total_deposits), 0) as "deposits!",
                COALESCE(SUM(total_borrows), 0) as "borrows!"
            FROM lending_pools
            WHERE active = true
            "#,
        )
        .fetch_one(&self.db)
        .await
        {
            self.registry
                .set_gauge("pool_total_deposits_xlm", row.deposits as u64)
                .await;
            self.registry
                .set_gauge("pool_total_borrows_xlm", row.borrows as u64)
                .await;
        }
    }

    async fn collect_proof_metrics(&self) {
        if let Ok(total) = sqlx::query_scalar!(
            r#"SELECT COUNT(*) as "count!" FROM proof_requests"#,
        )
        .fetch_one(&self.db)
        .await
        {
            self.registry
                .set_gauge("proof_requests_total", total as u64)
                .await;
        }

        if let Ok(failed) = sqlx::query_scalar!(
            r#"SELECT COUNT(*) as "count!" FROM proof_requests WHERE status = 'failed'"#,
        )
        .fetch_one(&self.db)
        .await
        {
            self.registry
                .set_gauge("proof_requests_failed_total", failed as u64)
                .await;
        }
    }

    async fn collect_user_metrics(&self) {
        if let Ok(total) = sqlx::query_scalar!(
            r#"SELECT COUNT(*) as "count!" FROM users"#,
        )
        .fetch_one(&self.db)
        .await
        {
            self.registry
                .set_gauge("users_total", total as u64)
                .await;
        }

        if let Ok(disputes) = sqlx::query_scalar!(
            r#"SELECT COUNT(*) as "count!" FROM disputes WHERE status = 'open'"#,
        )
        .fetch_one(&self.db)
        .await
        {
            self.registry
                .set_gauge("disputes_open", disputes as u64)
                .await;
        }
    }
}

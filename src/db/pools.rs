use sqlx::PgPool;
use uuid::Uuid;

use crate::error::AppError;
use crate::models::LendingPool;

pub async fn create_pool(
    db: &PgPool,
    name: &str,
    asset: &str,
    base_interest_rate_bps: i32,
    liquidation_threshold_bps: i32,
    base_ltv_bps: i32,
    reserve_factor_bps: i32,
) -> Result<LendingPool, AppError> {
    let id = Uuid::new_v4();
    let now = chrono::Utc::now();

    let row = sqlx::query_as!(
        LendingPoolRow,
        r#"
        INSERT INTO lending_pools (id, name, asset, base_interest_rate_bps, liquidation_threshold_bps, base_ltv_bps, reserve_factor_bps, created_at, updated_at)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $8)
        RETURNING id, name, asset, total_deposits, total_borrows, available_liquidity, utilization_rate, base_interest_rate_bps, liquidation_threshold_bps, base_ltv_bps, reserve_factor_bps, active, created_at, updated_at
        "#,
        id,
        name,
        asset,
        base_interest_rate_bps,
        liquidation_threshold_bps,
        base_ltv_bps,
        reserve_factor_bps,
        now,
    )
    .fetch_one(db)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?;

    Ok(row.into_pool())
}

pub async fn get_pool(db: &PgPool, id: Uuid) -> Result<LendingPool, AppError> {
    let row = sqlx::query_as!(
        LendingPoolRow,
        "SELECT id, name, asset, total_deposits, total_borrows, available_liquidity, utilization_rate, base_interest_rate_bps, liquidation_threshold_bps, base_ltv_bps, reserve_factor_bps, active, created_at, updated_at FROM lending_pools WHERE id = $1",
        id,
    )
    .fetch_optional(db)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?
    .ok_or_else(|| AppError::NotFound("Lending pool not found".into()))?;

    Ok(row.into_pool())
}

pub async fn list_active_pools(db: &PgPool, offset: i64, limit: i64) -> Result<(Vec<LendingPool>, i64), AppError> {
    let count: i64 = sqlx::query_scalar!("SELECT COUNT(*) FROM lending_pools WHERE active = true")
        .fetch_one(db)
        .await
        .map_err(|e| AppError::InternalError(e.to_string()))?
        .unwrap_or(0);

    let rows = sqlx::query_as!(
        LendingPoolRow,
        "SELECT id, name, asset, total_deposits, total_borrows, available_liquidity, utilization_rate, base_interest_rate_bps, liquidation_threshold_bps, base_ltv_bps, reserve_factor_bps, active, created_at, updated_at FROM lending_pools WHERE active = true ORDER BY total_deposits DESC LIMIT $1 OFFSET $2",
        limit,
        offset,
    )
    .fetch_all(db)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?;

    Ok((rows.into_iter().map(|r| r.into_pool()).collect(), count))
}

pub async fn update_pool_balances(
    db: &PgPool,
    id: Uuid,
    total_deposits: i64,
    total_borrows: i64,
) -> Result<(), AppError> {
    let available = total_deposits - total_borrows;
    let utilization = if total_deposits > 0 {
        total_borrows as f64 / total_deposits as f64
    } else {
        0.0
    };
    let now = chrono::Utc::now();

    sqlx::query!(
        "UPDATE lending_pools SET total_deposits = $1, total_borrows = $2, available_liquidity = $3, utilization_rate = $4, updated_at = $5 WHERE id = $6",
        total_deposits,
        total_borrows,
        available,
        utilization,
        now,
        id,
    )
    .execute(db)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?;

    Ok(())
}

struct LendingPoolRow {
    id: Uuid,
    name: String,
    asset: String,
    total_deposits: i64,
    total_borrows: i64,
    available_liquidity: i64,
    utilization_rate: f64,
    base_interest_rate_bps: i32,
    liquidation_threshold_bps: i32,
    base_ltv_bps: i32,
    reserve_factor_bps: i32,
    active: bool,
    created_at: chrono::DateTime<chrono::Utc>,
    updated_at: chrono::DateTime<chrono::Utc>,
}

impl LendingPoolRow {
    fn into_pool(self) -> LendingPool {
        LendingPool {
            id: self.id.to_string(),
            name: self.name,
            asset: self.asset,
            total_deposits: self.total_deposits as u64,
            total_borrows: self.total_borrows as u64,
            available_liquidity: self.available_liquidity as u64,
            utilization_rate: self.utilization_rate,
            base_interest_rate_bps: self.base_interest_rate_bps as u32,
            liquidation_threshold_bps: self.liquidation_threshold_bps as u32,
            base_ltv_bps: self.base_ltv_bps as u32,
            reserve_factor_bps: self.reserve_factor_bps as u32,
            active: self.active,
            created_at: self.created_at.timestamp(),
            updated_at: self.updated_at.timestamp(),
        }
    }
}

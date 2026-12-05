use sqlx::PgPool;
use uuid::Uuid;

use crate::error::AppError;
use crate::models::{CreditLine, CreditLineStatus};

pub async fn create_credit_line(
    pool: &PgPool,
    borrower_id: Uuid,
    pool_id: Uuid,
    amount: i64,
    collateral_amount: i64,
    interest_rate_bps: i32,
    ltv_ratio: f64,
) -> Result<CreditLine, AppError> {
    let id = Uuid::new_v4();
    let now = chrono::Utc::now();
    let health_factor = if amount > 0 {
        collateral_amount as f64 / amount as f64
    } else {
        999.0
    };

    let row = sqlx::query_as!(
        CreditLineRow,
        r#"
        INSERT INTO credit_lines (id, borrower_id, pool_id, amount, outstanding_balance, interest_rate_bps, health_factor, ltv_ratio, collateral_amount, status, opened_at)
        VALUES ($1, $2, $3, $4, $4, $5, $6, $7, $8, 'active', $9)
        RETURNING id, borrower_id, pool_id, amount, outstanding_balance, interest_rate_bps, health_factor, ltv_ratio, collateral_amount, status, opened_at, last_payment_at, maturity_at
        "#,
        id,
        borrower_id,
        pool_id,
        amount,
        interest_rate_bps,
        health_factor,
        ltv_ratio,
        collateral_amount,
        now,
    )
    .fetch_one(pool)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?;

    Ok(row.into_credit_line())
}

pub async fn get_credit_line(pool: &PgPool, id: Uuid) -> Result<CreditLine, AppError> {
    let row = sqlx::query_as!(
        CreditLineRow,
        "SELECT id, borrower_id, pool_id, amount, outstanding_balance, interest_rate_bps, health_factor, ltv_ratio, collateral_amount, status, opened_at, last_payment_at, maturity_at FROM credit_lines WHERE id = $1",
        id,
    )
    .fetch_optional(pool)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?
    .ok_or_else(|| AppError::NotFound("Credit line not found".into()))?;

    Ok(row.into_credit_line())
}

pub async fn list_user_credit_lines(pool: &PgPool, user_id: Uuid, offset: i64, limit: i64) -> Result<(Vec<CreditLine>, i64), AppError> {
    let count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM credit_lines WHERE borrower_id = $1",
        user_id,
    )
    .fetch_one(pool)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?
    .unwrap_or(0);

    let rows = sqlx::query_as!(
        CreditLineRow,
        "SELECT id, borrower_id, pool_id, amount, outstanding_balance, interest_rate_bps, health_factor, ltv_ratio, collateral_amount, status, opened_at, last_payment_at, maturity_at FROM credit_lines WHERE borrower_id = $1 ORDER BY opened_at DESC LIMIT $2 OFFSET $3",
        user_id,
        limit,
        offset,
    )
    .fetch_all(pool)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?;

    Ok((rows.into_iter().map(|r| r.into_credit_line()).collect(), count))
}

pub async fn list_pool_credit_lines(pool: &PgPool, pool_id: Uuid, status_filter: Option<&str>, offset: i64, limit: i64) -> Result<(Vec<CreditLine>, i64), AppError> {
    let (count, rows) = if let Some(status) = status_filter {
        let c: i64 = sqlx::query_scalar!(
            "SELECT COUNT(*) FROM credit_lines WHERE pool_id = $1 AND status = $2",
            pool_id,
            status,
        )
        .fetch_one(pool)
        .await
        .map_err(|e| AppError::InternalError(e.to_string()))?
        .unwrap_or(0);

        let r = sqlx::query_as!(
            CreditLineRow,
            "SELECT id, borrower_id, pool_id, amount, outstanding_balance, interest_rate_bps, health_factor, ltv_ratio, collateral_amount, status, opened_at, last_payment_at, maturity_at FROM credit_lines WHERE pool_id = $1 AND status = $2 ORDER BY health_factor ASC LIMIT $3 OFFSET $4",
            pool_id,
            status,
            limit,
            offset,
        )
        .fetch_all(pool)
        .await
        .map_err(|e| AppError::InternalError(e.to_string()))?;

        (c, r)
    } else {
        let c: i64 = sqlx::query_scalar!(
            "SELECT COUNT(*) FROM credit_lines WHERE pool_id = $1",
            pool_id,
        )
        .fetch_one(pool)
        .await
        .map_err(|e| AppError::InternalError(e.to_string()))?
        .unwrap_or(0);

        let r = sqlx::query_as!(
            CreditLineRow,
            "SELECT id, borrower_id, pool_id, amount, outstanding_balance, interest_rate_bps, health_factor, ltv_ratio, collateral_amount, status, opened_at, last_payment_at, maturity_at FROM credit_lines WHERE pool_id = $1 ORDER BY health_factor ASC LIMIT $2 OFFSET $3",
            pool_id,
            limit,
            offset,
        )
        .fetch_all(pool)
        .await
        .map_err(|e| AppError::InternalError(e.to_string()))?;

        (c, r)
    };

    Ok((rows.into_iter().map(|r| r.into_credit_line()).collect(), count))
}

pub async fn update_credit_line_balance(pool: &PgPool, id: Uuid, new_balance: i64, new_health_factor: f64) -> Result<(), AppError> {
    let now = chrono::Utc::now();
    sqlx::query!(
        "UPDATE credit_lines SET outstanding_balance = $1, health_factor = $2, last_payment_at = $3 WHERE id = $4",
        new_balance,
        new_health_factor,
        now,
        id,
    )
    .execute(pool)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?;

    Ok(())
}

pub async fn update_credit_line_status(pool: &PgPool, id: Uuid, status: &CreditLineStatus) -> Result<(), AppError> {
    let status_str = status_to_str(status);
    sqlx::query!("UPDATE credit_lines SET status = $1 WHERE id = $2", status_str, id)
        .execute(pool)
        .await
        .map_err(|e| AppError::InternalError(e.to_string()))?;

    Ok(())
}

pub async fn get_at_risk_credit_lines(pool: &PgPool, threshold: f64, limit: i64) -> Result<Vec<CreditLine>, AppError> {
    let rows = sqlx::query_as!(
        CreditLineRow,
        "SELECT id, borrower_id, pool_id, amount, outstanding_balance, interest_rate_bps, health_factor, ltv_ratio, collateral_amount, status, opened_at, last_payment_at, maturity_at FROM credit_lines WHERE status = 'active' AND health_factor < $1 ORDER BY health_factor ASC LIMIT $2",
        threshold,
        limit,
    )
    .fetch_all(pool)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?;

    Ok(rows.into_iter().map(|r| r.into_credit_line()).collect())
}

fn status_to_str(status: &CreditLineStatus) -> &'static str {
    match status {
        CreditLineStatus::Active => "active",
        CreditLineStatus::PaidOff => "paid_off",
        CreditLineStatus::Delinquent => "delinquent",
        CreditLineStatus::Liquidated => "liquidated",
        CreditLineStatus::Closed => "closed",
    }
}

fn str_to_status(s: &str) -> CreditLineStatus {
    match s {
        "active" => CreditLineStatus::Active,
        "paid_off" => CreditLineStatus::PaidOff,
        "delinquent" => CreditLineStatus::Delinquent,
        "liquidated" => CreditLineStatus::Liquidated,
        "closed" => CreditLineStatus::Closed,
        _ => CreditLineStatus::Active,
    }
}

struct CreditLineRow {
    id: Uuid,
    borrower_id: Uuid,
    pool_id: Uuid,
    amount: i64,
    outstanding_balance: i64,
    interest_rate_bps: i32,
    health_factor: f64,
    ltv_ratio: f64,
    collateral_amount: i64,
    status: String,
    opened_at: chrono::DateTime<chrono::Utc>,
    last_payment_at: Option<chrono::DateTime<chrono::Utc>>,
    maturity_at: Option<chrono::DateTime<chrono::Utc>>,
}

impl CreditLineRow {
    fn into_credit_line(self) -> CreditLine {
        CreditLine {
            id: self.id.to_string(),
            borrower_id: self.borrower_id.to_string(),
            pool_id: self.pool_id.to_string(),
            amount: self.amount as u64,
            outstanding_balance: self.outstanding_balance as u64,
            interest_rate_bps: self.interest_rate_bps as u32,
            health_factor: self.health_factor,
            ltv_ratio: self.ltv_ratio,
            collateral_amount: self.collateral_amount as u64,
            status: str_to_status(&self.status),
            opened_at: self.opened_at.timestamp(),
            last_payment_at: self.last_payment_at.map(|t| t.timestamp()),
            maturity_at: self.maturity_at.map(|t| t.timestamp()),
        }
    }
}

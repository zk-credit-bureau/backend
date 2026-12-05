use sqlx::PgPool;
use uuid::Uuid;

use crate::error::AppError;
use crate::models::{Transaction, TransactionStatus, TransactionType};

pub async fn create_transaction(
    pool: &PgPool,
    user_id: Uuid,
    tx_type: &TransactionType,
    amount: Option<i64>,
    asset: Option<&str>,
    pool_id: Option<Uuid>,
) -> Result<Transaction, AppError> {
    let id = Uuid::new_v4();
    let now = chrono::Utc::now();
    let tx_type_str = tx_type_to_str(tx_type);

    let row = sqlx::query_as!(
        TransactionRow,
        r#"
        INSERT INTO transactions (id, user_id, tx_type, amount, asset, pool_id, status, created_at)
        VALUES ($1, $2, $3, $4, $5, $6, 'pending', $7)
        RETURNING id, user_id, tx_type, tx_hash, amount, asset, pool_id, status, error_message, created_at, confirmed_at
        "#,
        id,
        user_id,
        tx_type_str,
        amount,
        asset,
        pool_id,
        now,
    )
    .fetch_one(pool)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?;

    Ok(row.into_transaction())
}

pub async fn update_transaction_status(
    pool: &PgPool,
    id: Uuid,
    status: &TransactionStatus,
    tx_hash: Option<&str>,
    error_message: Option<&str>,
) -> Result<(), AppError> {
    let status_str = status_to_str(status);
    let confirmed_at = if *status == TransactionStatus::Confirmed {
        Some(chrono::Utc::now())
    } else {
        None
    };

    sqlx::query!(
        r#"
        UPDATE transactions SET
            status = $1,
            tx_hash = COALESCE($2, tx_hash),
            error_message = COALESCE($3, error_message),
            confirmed_at = COALESCE($4, confirmed_at)
        WHERE id = $5
        "#,
        status_str,
        tx_hash,
        error_message,
        confirmed_at,
        id,
    )
    .execute(pool)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?;

    Ok(())
}

pub async fn list_user_transactions(
    pool: &PgPool,
    user_id: Uuid,
    tx_type_filter: Option<&str>,
    offset: i64,
    limit: i64,
) -> Result<(Vec<Transaction>, i64), AppError> {
    let count: i64 = if let Some(filter) = tx_type_filter {
        sqlx::query_scalar!(
            "SELECT COUNT(*) FROM transactions WHERE user_id = $1 AND tx_type = $2",
            user_id,
            filter,
        )
        .fetch_one(pool)
        .await
    } else {
        sqlx::query_scalar!(
            "SELECT COUNT(*) FROM transactions WHERE user_id = $1",
            user_id,
        )
        .fetch_one(pool)
        .await
    }
    .map_err(|e| AppError::InternalError(e.to_string()))?
    .unwrap_or(0);

    let rows = if let Some(filter) = tx_type_filter {
        sqlx::query_as!(
            TransactionRow,
            "SELECT id, user_id, tx_type, tx_hash, amount, asset, pool_id, status, error_message, created_at, confirmed_at FROM transactions WHERE user_id = $1 AND tx_type = $2 ORDER BY created_at DESC LIMIT $3 OFFSET $4",
            user_id,
            filter,
            limit,
            offset,
        )
        .fetch_all(pool)
        .await
    } else {
        sqlx::query_as!(
            TransactionRow,
            "SELECT id, user_id, tx_type, tx_hash, amount, asset, pool_id, status, error_message, created_at, confirmed_at FROM transactions WHERE user_id = $1 ORDER BY created_at DESC LIMIT $2 OFFSET $3",
            user_id,
            limit,
            offset,
        )
        .fetch_all(pool)
        .await
    }
    .map_err(|e| AppError::InternalError(e.to_string()))?;

    Ok((rows.into_iter().map(|r| r.into_transaction()).collect(), count))
}

fn tx_type_to_str(t: &TransactionType) -> &'static str {
    match t {
        TransactionType::Deposit => "deposit",
        TransactionType::Withdraw => "withdraw",
        TransactionType::Borrow => "borrow",
        TransactionType::Repay => "repay",
        TransactionType::Liquidation => "liquidation",
        TransactionType::AttestationMint => "attestation_mint",
        TransactionType::AttestationUpdate => "attestation_update",
        TransactionType::ProofSubmission => "proof_submission",
        TransactionType::DisputeFiled => "dispute_filed",
        TransactionType::DisputeResolved => "dispute_resolved",
    }
}

fn str_to_tx_type(s: &str) -> TransactionType {
    match s {
        "deposit" => TransactionType::Deposit,
        "withdraw" => TransactionType::Withdraw,
        "borrow" => TransactionType::Borrow,
        "repay" => TransactionType::Repay,
        "liquidation" => TransactionType::Liquidation,
        "attestation_mint" => TransactionType::AttestationMint,
        "attestation_update" => TransactionType::AttestationUpdate,
        "proof_submission" => TransactionType::ProofSubmission,
        "dispute_filed" => TransactionType::DisputeFiled,
        "dispute_resolved" => TransactionType::DisputeResolved,
        _ => TransactionType::Deposit,
    }
}

fn status_to_str(s: &TransactionStatus) -> &'static str {
    match s {
        TransactionStatus::Pending => "pending",
        TransactionStatus::Submitted => "submitted",
        TransactionStatus::Confirmed => "confirmed",
        TransactionStatus::Failed => "failed",
    }
}

fn str_to_status(s: &str) -> TransactionStatus {
    match s {
        "pending" => TransactionStatus::Pending,
        "submitted" => TransactionStatus::Submitted,
        "confirmed" => TransactionStatus::Confirmed,
        "failed" => TransactionStatus::Failed,
        _ => TransactionStatus::Pending,
    }
}

struct TransactionRow {
    id: Uuid,
    user_id: Uuid,
    tx_type: String,
    tx_hash: Option<String>,
    amount: Option<i64>,
    asset: Option<String>,
    pool_id: Option<Uuid>,
    status: String,
    error_message: Option<String>,
    created_at: chrono::DateTime<chrono::Utc>,
    confirmed_at: Option<chrono::DateTime<chrono::Utc>>,
}

impl TransactionRow {
    fn into_transaction(self) -> Transaction {
        Transaction {
            id: self.id.to_string(),
            user_id: self.user_id.to_string(),
            tx_type: str_to_tx_type(&self.tx_type),
            tx_hash: self.tx_hash,
            amount: self.amount.map(|a| a as u64),
            asset: self.asset,
            pool_id: self.pool_id.map(|p| p.to_string()),
            status: str_to_status(&self.status),
            error_message: self.error_message,
            created_at: self.created_at.timestamp(),
            confirmed_at: self.confirmed_at.map(|t| t.timestamp()),
        }
    }
}

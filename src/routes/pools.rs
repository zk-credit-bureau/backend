use axum::{
    extract::{Path, Query, State},
    routing::{get, post},
    Json, Router,
};
use serde::Serialize;
use uuid::Uuid;

use crate::auth::{AdminUser, AuthUser};
use crate::db;
use crate::error::AppError;
use crate::models::{
    BorrowRequest, CreatePoolRequest, CreditTier, DepositRequest,
    PaginatedResponse, PaginationParams, PoolStats, RepayRequest,
    TransactionType, WithdrawRequest,
};
use crate::services::scoring;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/pools", get(list_pools).post(create_pool))
        .route("/pools/:id", get(get_pool))
        .route("/pools/:id/stats", get(get_pool_stats))
        .route("/pools/:id/deposit", post(deposit))
        .route("/pools/:id/withdraw", post(withdraw))
        .route("/pools/:id/borrow", post(borrow))
        .route("/pools/:id/repay", post(repay))
}

async fn list_pools(
    State(state): State<AppState>,
    Query(pagination): Query<PaginationParams>,
) -> Result<Json<PaginatedResponse<crate::models::LendingPool>>, AppError> {
    let (pools, total) = db::pools::list_active_pools(
        &state.db,
        pagination.offset() as i64,
        pagination.per_page() as i64,
    )
    .await?;

    Ok(Json(PaginatedResponse::new(
        pools,
        pagination.page(),
        pagination.per_page(),
        total as u64,
    )))
}

async fn create_pool(
    State(state): State<AppState>,
    AdminUser(_claims): AdminUser,
    Json(req): Json<CreatePoolRequest>,
) -> Result<Json<crate::models::LendingPool>, AppError> {
    if req.base_ltv_bps > 9500 {
        return Err(AppError::BadRequest("Base LTV cannot exceed 95%".into()));
    }
    if req.liquidation_threshold_bps <= req.base_ltv_bps {
        return Err(AppError::BadRequest("Liquidation threshold must exceed base LTV".into()));
    }

    let pool = db::pools::create_pool(
        &state.db,
        &req.name,
        &req.asset,
        req.base_interest_rate_bps as i32,
        req.liquidation_threshold_bps as i32,
        req.base_ltv_bps as i32,
        req.reserve_factor_bps as i32,
    )
    .await?;

    Ok(Json(pool))
}

async fn get_pool(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<crate::models::LendingPool>, AppError> {
    let pool_id = id.parse::<Uuid>()
        .map_err(|_| AppError::BadRequest("Invalid pool ID".into()))?;
    let pool = db::pools::get_pool(&state.db, pool_id).await?;
    Ok(Json(pool))
}

async fn get_pool_stats(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<PoolStats>, AppError> {
    let pool_id = id.parse::<Uuid>()
        .map_err(|_| AppError::BadRequest("Invalid pool ID".into()))?;

    let pool = db::pools::get_pool(&state.db, pool_id).await?;

    let supply_apy = pool.compute_supply_rate() * 100.0;
    let borrow_apy = pool.compute_borrow_rate() * 100.0;

    Ok(Json(PoolStats {
        pool_id: pool.id,
        total_deposits: pool.total_deposits,
        total_borrows: pool.total_borrows,
        utilization_rate: pool.utilization_rate,
        supply_apy,
        borrow_apy,
        total_borrowers: 0,
        total_depositors: 0,
    }))
}

async fn deposit(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(id): Path<String>,
    Json(req): Json<DepositRequest>,
) -> Result<Json<DepositResponse>, AppError> {
    let pool_id = id.parse::<Uuid>()
        .map_err(|_| AppError::BadRequest("Invalid pool ID".into()))?;
    let user_id = claims.sub.parse::<Uuid>()
        .map_err(|_| AppError::BadRequest("Invalid user ID".into()))?;

    if req.amount == 0 {
        return Err(AppError::BadRequest("Deposit amount must be positive".into()));
    }

    let pool = db::pools::get_pool(&state.db, pool_id).await?;
    if !pool.active {
        return Err(AppError::BadRequest("Pool is not active".into()));
    }

    let tx = db::transactions::create_transaction(
        &state.db,
        user_id,
        &TransactionType::Deposit,
        Some(req.amount as i64),
        Some(&pool.asset),
        Some(pool_id),
    )
    .await?;

    let new_deposits = pool.total_deposits + req.amount;
    db::pools::update_pool_balances(&state.db, pool_id, new_deposits as i64, pool.total_borrows as i64).await?;

    Ok(Json(DepositResponse {
        transaction_id: tx.id,
        pool_id: pool.id,
        amount: req.amount,
        new_total_deposits: new_deposits,
    }))
}

#[derive(Serialize)]
struct DepositResponse {
    transaction_id: String,
    pool_id: String,
    amount: u64,
    new_total_deposits: u64,
}

async fn withdraw(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(id): Path<String>,
    Json(req): Json<WithdrawRequest>,
) -> Result<Json<WithdrawResponse>, AppError> {
    let pool_id = id.parse::<Uuid>()
        .map_err(|_| AppError::BadRequest("Invalid pool ID".into()))?;
    let user_id = claims.sub.parse::<Uuid>()
        .map_err(|_| AppError::BadRequest("Invalid user ID".into()))?;

    let pool = db::pools::get_pool(&state.db, pool_id).await?;

    if req.amount > pool.available_liquidity {
        return Err(AppError::BadRequest("Insufficient liquidity".into()));
    }

    let tx = db::transactions::create_transaction(
        &state.db,
        user_id,
        &TransactionType::Withdraw,
        Some(req.amount as i64),
        Some(&pool.asset),
        Some(pool_id),
    )
    .await?;

    let new_deposits = pool.total_deposits.saturating_sub(req.amount);
    db::pools::update_pool_balances(&state.db, pool_id, new_deposits as i64, pool.total_borrows as i64).await?;

    Ok(Json(WithdrawResponse {
        transaction_id: tx.id,
        pool_id: pool.id,
        amount: req.amount,
    }))
}

#[derive(Serialize)]
struct WithdrawResponse {
    transaction_id: String,
    pool_id: String,
    amount: u64,
}

async fn borrow(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(id): Path<String>,
    Json(req): Json<BorrowRequest>,
) -> Result<Json<BorrowResponse>, AppError> {
    let pool_id = id.parse::<Uuid>()
        .map_err(|_| AppError::BadRequest("Invalid pool ID".into()))?;
    let user_id = claims.sub.parse::<Uuid>()
        .map_err(|_| AppError::BadRequest("Invalid user ID".into()))?;

    let pool = db::pools::get_pool(&state.db, pool_id).await?;

    if req.amount > pool.available_liquidity {
        return Err(AppError::BadRequest("Insufficient pool liquidity".into()));
    }

    let attestation = db::attestations::get_active_attestation(&state.db, user_id).await?;
    let tier_boost = attestation
        .as_ref()
        .map(|a| a.tier.ltv_boost_bps())
        .unwrap_or(0);

    let max_borrow = scoring::max_borrow_amount(req.collateral_amount, pool.base_ltv_bps, tier_boost);
    if req.amount > max_borrow {
        return Err(AppError::BadRequest(format!(
            "Borrow amount exceeds max allowed ({max_borrow}) for your collateral and credit tier"
        )));
    }

    let ltv_ratio = req.amount as f64 / req.collateral_amount as f64;
    let health_factor = req.collateral_amount as f64 / req.amount as f64;

    let credit_line = db::credit_lines::create_credit_line(
        &state.db,
        user_id,
        pool_id,
        req.amount as i64,
        req.collateral_amount as i64,
        pool.base_interest_rate_bps as i32,
        ltv_ratio,
    )
    .await?;

    let tx = db::transactions::create_transaction(
        &state.db,
        user_id,
        &TransactionType::Borrow,
        Some(req.amount as i64),
        Some(&pool.asset),
        Some(pool_id),
    )
    .await?;

    let new_borrows = pool.total_borrows + req.amount;
    db::pools::update_pool_balances(&state.db, pool_id, pool.total_deposits as i64, new_borrows as i64).await?;

    Ok(Json(BorrowResponse {
        transaction_id: tx.id,
        credit_line_id: credit_line.id,
        pool_id: pool.id,
        amount: req.amount,
        collateral: req.collateral_amount,
        health_factor,
        tier_boost_bps: tier_boost,
    }))
}

#[derive(Serialize)]
struct BorrowResponse {
    transaction_id: String,
    credit_line_id: String,
    pool_id: String,
    amount: u64,
    collateral: u64,
    health_factor: f64,
    tier_boost_bps: u32,
}

#[derive(serde::Deserialize)]
struct RepayBody {
    credit_line_id: String,
    amount: u64,
}

async fn repay(
    State(state): State<AppState>,
    AuthUser(claims): AuthUser,
    Path(id): Path<String>,
    Json(req): Json<RepayBody>,
) -> Result<Json<RepayResponse>, AppError> {
    let pool_id = id.parse::<Uuid>()
        .map_err(|_| AppError::BadRequest("Invalid pool ID".into()))?;
    let user_id = claims.sub.parse::<Uuid>()
        .map_err(|_| AppError::BadRequest("Invalid user ID".into()))?;
    let credit_line_id = req.credit_line_id.parse::<Uuid>()
        .map_err(|_| AppError::BadRequest("Invalid credit line ID".into()))?;

    let credit_line = db::credit_lines::get_credit_line(&state.db, credit_line_id).await?;
    if credit_line.borrower_id != claims.sub {
        return Err(AppError::Unauthorized("Cannot repay another user's credit line".into()));
    }

    let repay_amount = req.amount.min(credit_line.outstanding_balance);
    let new_balance = credit_line.outstanding_balance - repay_amount;
    let new_health = if new_balance > 0 {
        credit_line.collateral_amount as f64 / new_balance as f64
    } else {
        f64::MAX
    };

    db::credit_lines::update_credit_line_balance(
        &state.db,
        credit_line_id,
        new_balance as i64,
        new_health,
    )
    .await?;

    if new_balance == 0 {
        db::credit_lines::update_credit_line_status(
            &state.db,
            credit_line_id,
            &crate::models::CreditLineStatus::PaidOff,
        )
        .await?;
    }

    let tx = db::transactions::create_transaction(
        &state.db,
        user_id,
        &TransactionType::Repay,
        Some(repay_amount as i64),
        None,
        Some(pool_id),
    )
    .await?;

    let pool = db::pools::get_pool(&state.db, pool_id).await?;
    let new_borrows = pool.total_borrows.saturating_sub(repay_amount);
    db::pools::update_pool_balances(&state.db, pool_id, pool.total_deposits as i64, new_borrows as i64).await?;

    Ok(Json(RepayResponse {
        transaction_id: tx.id,
        credit_line_id: credit_line.id,
        amount_repaid: repay_amount,
        remaining_balance: new_balance,
        new_health_factor: new_health,
        fully_repaid: new_balance == 0,
    }))
}

#[derive(Serialize)]
struct RepayResponse {
    transaction_id: String,
    credit_line_id: String,
    amount_repaid: u64,
    remaining_balance: u64,
    new_health_factor: f64,
    fully_repaid: bool,
}

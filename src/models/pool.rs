use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LendingPool {
    pub id: String,
    pub name: String,
    pub asset: String,
    pub total_deposits: u64,
    pub total_borrows: u64,
    pub available_liquidity: u64,
    pub utilization_rate: f64,
    pub base_interest_rate_bps: u32,
    pub liquidation_threshold_bps: u32,
    pub base_ltv_bps: u32,
    pub reserve_factor_bps: u32,
    pub active: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Deserialize)]
pub struct CreatePoolRequest {
    pub name: String,
    pub asset: String,
    pub base_interest_rate_bps: u32,
    pub liquidation_threshold_bps: u32,
    pub base_ltv_bps: u32,
    pub reserve_factor_bps: u32,
}

#[derive(Debug, Deserialize)]
pub struct DepositRequest {
    pub amount: u64,
}

#[derive(Debug, Deserialize)]
pub struct WithdrawRequest {
    pub amount: u64,
}

#[derive(Debug, Deserialize)]
pub struct BorrowRequest {
    pub amount: u64,
    pub collateral_amount: u64,
}

#[derive(Debug, Serialize)]
pub struct PoolStats {
    pub pool_id: String,
    pub total_deposits: u64,
    pub total_borrows: u64,
    pub utilization_rate: f64,
    pub supply_apy: f64,
    pub borrow_apy: f64,
    pub total_borrowers: u64,
    pub total_depositors: u64,
}

impl LendingPool {
    pub fn compute_utilization(&self) -> f64 {
        if self.total_deposits == 0 {
            return 0.0;
        }
        self.total_borrows as f64 / self.total_deposits as f64
    }

    pub fn effective_ltv_bps(&self, tier_boost_bps: u32) -> u32 {
        (self.base_ltv_bps + tier_boost_bps).min(9500)
    }

    pub fn compute_borrow_rate(&self) -> f64 {
        let utilization = self.compute_utilization();
        let base = self.base_interest_rate_bps as f64 / 10000.0;
        if utilization < 0.8 {
            base + utilization * 0.05
        } else {
            base + 0.04 + (utilization - 0.8) * 0.75
        }
    }

    pub fn compute_supply_rate(&self) -> f64 {
        let borrow_rate = self.compute_borrow_rate();
        let utilization = self.compute_utilization();
        let reserve = self.reserve_factor_bps as f64 / 10000.0;
        borrow_rate * utilization * (1.0 - reserve)
    }
}

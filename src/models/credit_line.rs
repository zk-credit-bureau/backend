use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreditLine {
    pub id: String,
    pub borrower_id: String,
    pub pool_id: String,
    pub amount: u64,
    pub outstanding_balance: u64,
    pub interest_rate_bps: u32,
    pub health_factor: f64,
    pub ltv_ratio: f64,
    pub collateral_amount: u64,
    pub status: CreditLineStatus,
    pub opened_at: i64,
    pub last_payment_at: Option<i64>,
    pub maturity_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CreditLineStatus {
    Active,
    PaidOff,
    Delinquent,
    Liquidated,
    Closed,
}

#[derive(Debug, Deserialize)]
pub struct OpenCreditLineRequest {
    pub pool_id: String,
    pub amount: u64,
    pub collateral_amount: u64,
}

#[derive(Debug, Deserialize)]
pub struct RepayRequest {
    pub amount: u64,
}

impl CreditLine {
    pub fn compute_health_factor(&self) -> f64 {
        if self.outstanding_balance == 0 {
            return f64::MAX;
        }
        self.collateral_amount as f64 / self.outstanding_balance as f64
    }

    pub fn is_at_risk(&self) -> bool {
        self.health_factor < 1.2
    }

    pub fn is_liquidatable(&self) -> bool {
        self.health_factor < 1.0
    }
}

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreditReport {
    pub id: String,
    pub user_id: String,
    pub data_sources: Vec<SourceContribution>,
    pub raw_signals: Vec<FinancialSignal>,
    pub computed_score: u32,
    pub confidence: f64,
    pub generated_at: i64,
    pub expires_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceContribution {
    pub source_id: String,
    pub source_name: String,
    pub weight: f64,
    pub raw_score: f64,
    pub weighted_score: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FinancialSignal {
    pub signal_type: SignalType,
    pub value: f64,
    pub source_id: String,
    pub timestamp: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SignalType {
    PaymentHistory,
    CreditUtilization,
    AccountAge,
    CreditMix,
    RecentInquiries,
    DebtToIncome,
    OnChainActivity,
    DeFiRepaymentHistory,
}

#[derive(Debug, Serialize)]
pub struct ScoreSummary {
    pub current_score: u32,
    pub previous_score: Option<u32>,
    pub score_change: i32,
    pub tier: String,
    pub confidence: f64,
    pub last_updated: i64,
    pub next_update: i64,
}

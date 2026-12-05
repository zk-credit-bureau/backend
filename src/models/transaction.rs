use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transaction {
    pub id: String,
    pub user_id: String,
    pub tx_type: TransactionType,
    pub tx_hash: Option<String>,
    pub amount: Option<u64>,
    pub asset: Option<String>,
    pub pool_id: Option<String>,
    pub status: TransactionStatus,
    pub error_message: Option<String>,
    pub created_at: i64,
    pub confirmed_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TransactionType {
    Deposit,
    Withdraw,
    Borrow,
    Repay,
    Liquidation,
    AttestationMint,
    AttestationUpdate,
    ProofSubmission,
    DisputeFiled,
    DisputeResolved,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TransactionStatus {
    Pending,
    Submitted,
    Confirmed,
    Failed,
}

impl Transaction {
    pub fn is_financial(&self) -> bool {
        matches!(
            self.tx_type,
            TransactionType::Deposit
                | TransactionType::Withdraw
                | TransactionType::Borrow
                | TransactionType::Repay
                | TransactionType::Liquidation
        )
    }
}

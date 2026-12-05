use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreditDataSource {
    pub id: String,
    pub name: String,
    pub source_type: DataSourceType,
    pub endpoint: String,
    pub api_key_ref: Option<String>,
    pub weight: f64,
    pub active: bool,
    pub last_fetched_at: Option<i64>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DataSourceType {
    BankApi,
    CreditBureau,
    BlockchainIndexer,
    DeFiProtocol,
    PaymentProcessor,
    TaxAuthority,
    EmploymentVerifier,
}

#[derive(Debug, Deserialize)]
pub struct RegisterDataSourceRequest {
    pub name: String,
    pub source_type: DataSourceType,
    pub endpoint: String,
    pub api_key_ref: Option<String>,
    pub weight: f64,
}

#[derive(Debug, Deserialize)]
pub struct UpdateDataSourceRequest {
    pub name: Option<String>,
    pub endpoint: Option<String>,
    pub weight: Option<f64>,
    pub active: Option<bool>,
}

impl CreditDataSource {
    pub fn is_blockchain_source(&self) -> bool {
        matches!(
            self.source_type,
            DataSourceType::BlockchainIndexer | DataSourceType::DeFiProtocol
        )
    }
}

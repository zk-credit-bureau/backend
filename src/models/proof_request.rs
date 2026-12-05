use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProofRequest {
    pub id: String,
    pub user_id: String,
    pub circuit_id: String,
    pub status: ProofStatus,
    pub input_hash: String,
    pub public_inputs: Vec<String>,
    pub proof_data: Option<String>,
    pub error_message: Option<String>,
    pub retries: u32,
    pub created_at: i64,
    pub started_at: Option<i64>,
    pub completed_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ProofStatus {
    Pending,
    Generating,
    Completed,
    Failed,
    Expired,
}

#[derive(Debug, Deserialize)]
pub struct CreateProofRequest {
    pub circuit_id: String,
    pub credit_report_id: String,
}

#[derive(Debug, Serialize)]
pub struct ProofResult {
    pub request_id: String,
    pub status: ProofStatus,
    pub proof_data: Option<String>,
    pub public_inputs: Vec<String>,
    pub verification_key_hash: Option<String>,
    pub generated_at: Option<i64>,
}

impl ProofRequest {
    pub fn is_terminal(&self) -> bool {
        matches!(self.status, ProofStatus::Completed | ProofStatus::Failed | ProofStatus::Expired)
    }

    pub fn can_retry(&self) -> bool {
        self.status == ProofStatus::Failed && self.retries < 3
    }
}

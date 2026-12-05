use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Dispute {
    pub id: String,
    pub challenger_id: String,
    pub subject_id: String,
    pub attestation_id: Option<String>,
    pub reason: DisputeReason,
    pub description: String,
    pub evidence_hash: Option<String>,
    pub status: DisputeStatus,
    pub resolution_note: Option<String>,
    pub resolved_by: Option<String>,
    pub filed_at: i64,
    pub resolved_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DisputeReason {
    FraudulentProof,
    IncorrectScore,
    StaleData,
    IdentityTheft,
    DataSourceError,
    Other,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DisputeStatus {
    Open,
    UnderReview,
    Resolved,
    Rejected,
    Escalated,
}

#[derive(Debug, Deserialize)]
pub struct FileDisputeRequest {
    pub subject_id: String,
    pub attestation_id: Option<String>,
    pub reason: DisputeReason,
    pub description: String,
    pub evidence_hash: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ResolveDisputeRequest {
    pub outcome: DisputeOutcome,
    pub resolution_note: String,
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DisputeOutcome {
    Valid,
    Invalid,
    Escalate,
}

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreditAttestation {
    pub id: String,
    pub user_id: String,
    pub tier: CreditTier,
    pub score_commitment: String,
    pub proof_hash: String,
    pub issued_at: i64,
    pub expires_at: i64,
    pub on_chain_tx: Option<String>,
    pub nonce: u64,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CreditTier {
    Prime,
    NearPrime,
    Subprime,
    DeepSubprime,
    Unscored,
}

impl CreditTier {
    pub fn from_score(score: u32) -> Self {
        match score {
            740..=850 => CreditTier::Prime,
            670..=739 => CreditTier::NearPrime,
            580..=669 => CreditTier::Subprime,
            300..=579 => CreditTier::DeepSubprime,
            _ => CreditTier::Unscored,
        }
    }

    pub fn ltv_boost_bps(&self) -> u32 {
        match self {
            CreditTier::Prime => 2000,
            CreditTier::NearPrime => 1200,
            CreditTier::Subprime => 500,
            CreditTier::DeepSubprime => 100,
            CreditTier::Unscored => 0,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct CreateAttestationRequest {
    pub proof_hash: String,
    pub score_commitment: String,
}

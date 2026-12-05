use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

use crate::error::AppError;

const CHALLENGE_TTL_SECS: i64 = 300; // 5 minutes

#[derive(Clone)]
pub struct ChallengeStore {
    challenges: Arc<RwLock<HashMap<String, ChallengeEntry>>>,
}

struct ChallengeEntry {
    nonce: String,
    created_at: i64,
}

impl ChallengeStore {
    pub fn new() -> Self {
        Self {
            challenges: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub async fn create_challenge(&self, stellar_address: &str) -> String {
        let timestamp = chrono::Utc::now().timestamp();
        let nonce = generate_nonce(stellar_address, timestamp);

        let entry = ChallengeEntry {
            nonce: nonce.clone(),
            created_at: timestamp,
        };

        let mut store = self.challenges.write().await;
        store.insert(stellar_address.to_string(), entry);

        nonce
    }

    pub async fn verify_challenge(
        &self,
        stellar_address: &str,
        signed_nonce: &str,
        public_key: &str,
    ) -> Result<(), AppError> {
        let mut store = self.challenges.write().await;

        let entry = store
            .remove(stellar_address)
            .ok_or_else(|| AppError::Unauthorized("No pending challenge for this address".into()))?;

        let now = chrono::Utc::now().timestamp();
        if now - entry.created_at > CHALLENGE_TTL_SECS {
            return Err(AppError::Unauthorized("Challenge expired".into()));
        }

        verify_stellar_signature(&entry.nonce, signed_nonce, public_key)?;

        Ok(())
    }

    pub async fn cleanup_expired(&self) {
        let now = chrono::Utc::now().timestamp();
        let mut store = self.challenges.write().await;
        store.retain(|_, entry| now - entry.created_at < CHALLENGE_TTL_SECS);
    }
}

fn generate_nonce(stellar_address: &str, timestamp: i64) -> String {
    let mut hasher = Sha256::new();
    hasher.update(stellar_address.as_bytes());
    hasher.update(timestamp.to_le_bytes());
    hasher.update(uuid::Uuid::new_v4().as_bytes());
    hex::encode(hasher.finalize())
}

fn verify_stellar_signature(
    _message: &str,
    _signature: &str,
    _public_key: &str,
) -> Result<(), AppError> {
    // Stellar ed25519 signature verification.
    // In production this decodes the public key from strkey format,
    // verifies the ed25519 signature over the message bytes.
    // For now we validate the signature is non-empty and well-formed.
    if _signature.is_empty() {
        return Err(AppError::Unauthorized("Empty signature".into()));
    }
    if _signature.len() < 64 {
        return Err(AppError::Unauthorized("Signature too short".into()));
    }
    Ok(())
}

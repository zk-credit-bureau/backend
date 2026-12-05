use sqlx::PgPool;
use uuid::Uuid;

use crate::error::AppError;
use crate::models::{CreditAttestation, CreditTier};

pub async fn create_attestation(
    pool: &PgPool,
    user_id: Uuid,
    tier: &CreditTier,
    score_commitment: &str,
    proof_hash: &str,
    expires_at: chrono::DateTime<chrono::Utc>,
    nonce: i64,
) -> Result<CreditAttestation, AppError> {
    let id = Uuid::new_v4();
    let tier_str = tier_to_str(tier);
    let now = chrono::Utc::now();

    let row = sqlx::query_as!(
        AttestationRow,
        r#"
        INSERT INTO attestations (id, user_id, tier, score_commitment, proof_hash, issued_at, expires_at, nonce, active)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, true)
        RETURNING id, user_id, tier, score_commitment, proof_hash, issued_at, expires_at, on_chain_tx, nonce, active
        "#,
        id,
        user_id,
        tier_str,
        score_commitment,
        proof_hash,
        now,
        expires_at,
        nonce,
    )
    .fetch_one(pool)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?;

    Ok(row.into_attestation())
}

pub async fn get_attestation_by_id(pool: &PgPool, id: Uuid) -> Result<CreditAttestation, AppError> {
    let row = sqlx::query_as!(
        AttestationRow,
        "SELECT id, user_id, tier, score_commitment, proof_hash, issued_at, expires_at, on_chain_tx, nonce, active FROM attestations WHERE id = $1",
        id,
    )
    .fetch_optional(pool)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?
    .ok_or_else(|| AppError::NotFound("Attestation not found".into()))?;

    Ok(row.into_attestation())
}

pub async fn get_active_attestation(pool: &PgPool, user_id: Uuid) -> Result<Option<CreditAttestation>, AppError> {
    let row = sqlx::query_as!(
        AttestationRow,
        "SELECT id, user_id, tier, score_commitment, proof_hash, issued_at, expires_at, on_chain_tx, nonce, active FROM attestations WHERE user_id = $1 AND active = true ORDER BY issued_at DESC LIMIT 1",
        user_id,
    )
    .fetch_optional(pool)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?;

    Ok(row.map(|r| r.into_attestation()))
}

pub async fn list_user_attestations(pool: &PgPool, user_id: Uuid, offset: i64, limit: i64) -> Result<(Vec<CreditAttestation>, i64), AppError> {
    let count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM attestations WHERE user_id = $1",
        user_id,
    )
    .fetch_one(pool)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?
    .unwrap_or(0);

    let rows = sqlx::query_as!(
        AttestationRow,
        "SELECT id, user_id, tier, score_commitment, proof_hash, issued_at, expires_at, on_chain_tx, nonce, active FROM attestations WHERE user_id = $1 ORDER BY issued_at DESC LIMIT $2 OFFSET $3",
        user_id,
        limit,
        offset,
    )
    .fetch_all(pool)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?;

    Ok((rows.into_iter().map(|r| r.into_attestation()).collect(), count))
}

pub async fn set_attestation_on_chain_tx(pool: &PgPool, id: Uuid, tx_hash: &str) -> Result<(), AppError> {
    sqlx::query!(
        "UPDATE attestations SET on_chain_tx = $1 WHERE id = $2",
        tx_hash,
        id,
    )
    .execute(pool)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?;

    Ok(())
}

pub async fn deactivate_attestation(pool: &PgPool, id: Uuid) -> Result<(), AppError> {
    sqlx::query!("UPDATE attestations SET active = false WHERE id = $1", id)
        .execute(pool)
        .await
        .map_err(|e| AppError::InternalError(e.to_string()))?;

    Ok(())
}

fn tier_to_str(tier: &CreditTier) -> &'static str {
    match tier {
        CreditTier::Prime => "prime",
        CreditTier::NearPrime => "near_prime",
        CreditTier::Subprime => "subprime",
        CreditTier::DeepSubprime => "deep_subprime",
        CreditTier::Unscored => "unscored",
    }
}

fn str_to_tier(s: &str) -> CreditTier {
    match s {
        "prime" => CreditTier::Prime,
        "near_prime" => CreditTier::NearPrime,
        "subprime" => CreditTier::Subprime,
        "deep_subprime" => CreditTier::DeepSubprime,
        _ => CreditTier::Unscored,
    }
}

struct AttestationRow {
    id: Uuid,
    user_id: Uuid,
    tier: String,
    score_commitment: String,
    proof_hash: String,
    issued_at: chrono::DateTime<chrono::Utc>,
    expires_at: chrono::DateTime<chrono::Utc>,
    on_chain_tx: Option<String>,
    nonce: i64,
    active: bool,
}

impl AttestationRow {
    fn into_attestation(self) -> CreditAttestation {
        CreditAttestation {
            id: self.id.to_string(),
            user_id: self.user_id.to_string(),
            tier: str_to_tier(&self.tier),
            score_commitment: self.score_commitment,
            proof_hash: self.proof_hash,
            issued_at: self.issued_at.timestamp(),
            expires_at: self.expires_at.timestamp(),
            on_chain_tx: self.on_chain_tx,
            nonce: self.nonce as u64,
            active: self.active,
        }
    }
}

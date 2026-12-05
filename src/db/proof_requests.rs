use sqlx::PgPool;
use uuid::Uuid;

use crate::error::AppError;
use crate::models::{ProofRequest, ProofStatus};

pub async fn create_proof_request(
    pool: &PgPool,
    user_id: Uuid,
    circuit_id: &str,
    input_hash: &str,
    public_inputs: &[String],
) -> Result<ProofRequest, AppError> {
    let id = Uuid::new_v4();
    let now = chrono::Utc::now();
    let inputs_json = serde_json::to_value(public_inputs)
        .map_err(|e| AppError::InternalError(e.to_string()))?;

    let row = sqlx::query_as!(
        ProofRequestRow,
        r#"
        INSERT INTO proof_requests (id, user_id, circuit_id, status, input_hash, public_inputs, created_at)
        VALUES ($1, $2, $3, 'pending', $4, $5, $6)
        RETURNING id, user_id, circuit_id, status, input_hash, public_inputs, proof_data, error_message, retries, created_at, started_at, completed_at
        "#,
        id,
        user_id,
        circuit_id,
        input_hash,
        inputs_json,
        now,
    )
    .fetch_one(pool)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?;

    Ok(row.into_proof_request())
}

pub async fn get_proof_request(pool: &PgPool, id: Uuid) -> Result<ProofRequest, AppError> {
    let row = sqlx::query_as!(
        ProofRequestRow,
        "SELECT id, user_id, circuit_id, status, input_hash, public_inputs, proof_data, error_message, retries, created_at, started_at, completed_at FROM proof_requests WHERE id = $1",
        id,
    )
    .fetch_optional(pool)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?
    .ok_or_else(|| AppError::NotFound("Proof request not found".into()))?;

    Ok(row.into_proof_request())
}

pub async fn update_proof_status(
    pool: &PgPool,
    id: Uuid,
    status: &ProofStatus,
    proof_data: Option<&str>,
    error_message: Option<&str>,
) -> Result<(), AppError> {
    let status_str = status_to_str(status);
    let now = chrono::Utc::now();

    let (started, completed) = match status {
        ProofStatus::Generating => (Some(now), None),
        ProofStatus::Completed | ProofStatus::Failed => (None, Some(now)),
        _ => (None, None),
    };

    sqlx::query!(
        r#"
        UPDATE proof_requests SET
            status = $1,
            proof_data = COALESCE($2, proof_data),
            error_message = COALESCE($3, error_message),
            started_at = COALESCE($4, started_at),
            completed_at = COALESCE($5, completed_at)
        WHERE id = $6
        "#,
        status_str,
        proof_data,
        error_message,
        started,
        completed,
        id,
    )
    .execute(pool)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?;

    Ok(())
}

pub async fn increment_retry(pool: &PgPool, id: Uuid) -> Result<u32, AppError> {
    let retries: i32 = sqlx::query_scalar!(
        "UPDATE proof_requests SET retries = retries + 1, status = 'pending' WHERE id = $1 RETURNING retries",
        id,
    )
    .fetch_one(pool)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?;

    Ok(retries as u32)
}

pub async fn list_user_proof_requests(pool: &PgPool, user_id: Uuid, offset: i64, limit: i64) -> Result<(Vec<ProofRequest>, i64), AppError> {
    let count: i64 = sqlx::query_scalar!(
        "SELECT COUNT(*) FROM proof_requests WHERE user_id = $1",
        user_id,
    )
    .fetch_one(pool)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?
    .unwrap_or(0);

    let rows = sqlx::query_as!(
        ProofRequestRow,
        "SELECT id, user_id, circuit_id, status, input_hash, public_inputs, proof_data, error_message, retries, created_at, started_at, completed_at FROM proof_requests WHERE user_id = $1 ORDER BY created_at DESC LIMIT $2 OFFSET $3",
        user_id,
        limit,
        offset,
    )
    .fetch_all(pool)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?;

    Ok((rows.into_iter().map(|r| r.into_proof_request()).collect(), count))
}

fn status_to_str(status: &ProofStatus) -> &'static str {
    match status {
        ProofStatus::Pending => "pending",
        ProofStatus::Generating => "generating",
        ProofStatus::Completed => "completed",
        ProofStatus::Failed => "failed",
        ProofStatus::Expired => "expired",
    }
}

fn str_to_status(s: &str) -> ProofStatus {
    match s {
        "pending" => ProofStatus::Pending,
        "generating" => ProofStatus::Generating,
        "completed" => ProofStatus::Completed,
        "failed" => ProofStatus::Failed,
        "expired" => ProofStatus::Expired,
        _ => ProofStatus::Pending,
    }
}

struct ProofRequestRow {
    id: Uuid,
    user_id: Uuid,
    circuit_id: String,
    status: String,
    input_hash: String,
    public_inputs: serde_json::Value,
    proof_data: Option<String>,
    error_message: Option<String>,
    retries: i32,
    created_at: chrono::DateTime<chrono::Utc>,
    started_at: Option<chrono::DateTime<chrono::Utc>>,
    completed_at: Option<chrono::DateTime<chrono::Utc>>,
}

impl ProofRequestRow {
    fn into_proof_request(self) -> ProofRequest {
        let public_inputs: Vec<String> = serde_json::from_value(self.public_inputs).unwrap_or_default();
        ProofRequest {
            id: self.id.to_string(),
            user_id: self.user_id.to_string(),
            circuit_id: self.circuit_id,
            status: str_to_status(&self.status),
            input_hash: self.input_hash,
            public_inputs,
            proof_data: self.proof_data,
            error_message: self.error_message,
            retries: self.retries as u32,
            created_at: self.created_at.timestamp(),
            started_at: self.started_at.map(|t| t.timestamp()),
            completed_at: self.completed_at.map(|t| t.timestamp()),
        }
    }
}

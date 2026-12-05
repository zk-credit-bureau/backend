use sqlx::PgPool;
use std::sync::Arc;

use crate::services::proof::ProofGenerationService;
use crate::ws::broadcaster::BroadcastSender;

pub struct ProofProcessorJob {
    db: PgPool,
    proof_service: Arc<ProofGenerationService>,
    broadcaster: BroadcastSender,
}

impl ProofProcessorJob {
    pub fn new(
        db: PgPool,
        proof_service: Arc<ProofGenerationService>,
        broadcaster: BroadcastSender,
    ) -> Self {
        Self {
            db,
            proof_service,
            broadcaster,
        }
    }

    pub async fn run(&self) -> Result<(), super::runner::JobError> {
        let pending_requests = self
            .fetch_pending_requests()
            .await
            .map_err(|e| super::runner::JobError {
                message: format!("Failed to fetch pending proofs: {e}"),
                retryable: true,
            })?;

        if pending_requests.is_empty() {
            return Ok(());
        }

        tracing::info!(count = pending_requests.len(), "Processing pending proof requests");

        for request in pending_requests {
            match self.process_single(request.id, &request.circuit_id, &request.input_hash).await {
                Ok(proof_hash) => {
                    self.mark_completed(request.id, &proof_hash).await.ok();
                    self.broadcaster.send(
                        crate::ws::broadcaster::BroadcastEvent::ProofCompleted {
                            user_id: request.user_id,
                            request_id: request.id,
                            status: "completed".to_string(),
                            proof_hash: Some(proof_hash),
                        },
                    );
                }
                Err(e) => {
                    tracing::error!(
                        request_id = %request.id,
                        error = %e,
                        "Proof generation failed"
                    );
                    self.mark_failed(request.id, &e).await.ok();
                    self.broadcaster.send(
                        crate::ws::broadcaster::BroadcastEvent::ProofFailed {
                            user_id: request.user_id,
                            request_id: request.id,
                            error: e.clone(),
                        },
                    );
                }
            }
        }

        Ok(())
    }

    async fn fetch_pending_requests(&self) -> Result<Vec<PendingProofRow>, String> {
        sqlx::query_as!(
            PendingProofRow,
            r#"
            SELECT id, user_id, circuit_id, input_hash
            FROM proof_requests
            WHERE status = 'pending'
            ORDER BY created_at ASC
            LIMIT 10
            "#
        )
        .fetch_all(&self.db)
        .await
        .map_err(|e| e.to_string())
    }

    async fn process_single(
        &self,
        request_id: uuid::Uuid,
        circuit_id: &str,
        input_hash: &str,
    ) -> Result<String, String> {
        self.proof_service
            .generate_proof(circuit_id, input_hash)
            .await
            .map_err(|e| format!("Proof generation error for {request_id}: {e}"))
    }

    async fn mark_completed(&self, request_id: uuid::Uuid, proof_hash: &str) -> Result<(), String> {
        sqlx::query!(
            r#"
            UPDATE proof_requests
            SET status = 'completed', proof_data = $2, completed_at = NOW()
            WHERE id = $1
            "#,
            request_id,
            proof_hash,
        )
        .execute(&self.db)
        .await
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    async fn mark_failed(&self, request_id: uuid::Uuid, error: &str) -> Result<(), String> {
        sqlx::query!(
            r#"
            UPDATE proof_requests
            SET status = 'failed', error_message = $2
            WHERE id = $1
            "#,
            request_id,
            error,
        )
        .execute(&self.db)
        .await
        .map_err(|e| e.to_string())?;
        Ok(())
    }
}

struct PendingProofRow {
    id: uuid::Uuid,
    user_id: uuid::Uuid,
    circuit_id: String,
    input_hash: String,
}

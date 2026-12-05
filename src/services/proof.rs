use sha2::{Digest, Sha256};
use sqlx::PgPool;
use uuid::Uuid;

use crate::db;
use crate::error::AppError;
use crate::models::{CreditReport, ProofRequest, ProofStatus};

pub struct ProofGenerationService {
    db: PgPool,
}

#[derive(Debug, Clone)]
pub struct CircuitConfig {
    pub circuit_id: String,
    pub name: String,
    pub min_inputs: usize,
    pub max_inputs: usize,
    pub supported_tiers: Vec<String>,
}

#[derive(Debug)]
pub struct WitnessData {
    pub private_inputs: Vec<Vec<u8>>,
    pub public_inputs: Vec<String>,
    pub input_hash: String,
}

impl ProofGenerationService {
    pub fn new(db: PgPool) -> Self {
        Self { db }
    }

    pub fn available_circuits() -> Vec<CircuitConfig> {
        vec![
            CircuitConfig {
                circuit_id: "credit_score_range_v1".into(),
                name: "Credit Score Range Proof".into(),
                min_inputs: 1,
                max_inputs: 10,
                supported_tiers: vec!["prime".into(), "near_prime".into(), "subprime".into(), "deep_subprime".into()],
            },
            CircuitConfig {
                circuit_id: "income_threshold_v1".into(),
                name: "Income Threshold Proof".into(),
                min_inputs: 1,
                max_inputs: 5,
                supported_tiers: vec!["prime".into(), "near_prime".into()],
            },
            CircuitConfig {
                circuit_id: "payment_history_v1".into(),
                name: "Payment History Proof".into(),
                min_inputs: 1,
                max_inputs: 20,
                supported_tiers: vec!["prime".into(), "near_prime".into(), "subprime".into()],
            },
        ]
    }

    pub fn get_circuit(circuit_id: &str) -> Option<CircuitConfig> {
        Self::available_circuits()
            .into_iter()
            .find(|c| c.circuit_id == circuit_id)
    }

    pub async fn create_request(
        &self,
        user_id: Uuid,
        circuit_id: &str,
        report: &CreditReport,
    ) -> Result<ProofRequest, AppError> {
        let circuit = Self::get_circuit(circuit_id)
            .ok_or_else(|| AppError::BadRequest(format!("Unknown circuit: {circuit_id}")))?;

        let witness = self.generate_witness(&circuit, report)?;

        if witness.public_inputs.len() < circuit.min_inputs {
            return Err(AppError::BadRequest(format!(
                "Insufficient inputs for circuit {}: need at least {}, got {}",
                circuit_id, circuit.min_inputs, witness.public_inputs.len()
            )));
        }

        let request = db::proof_requests::create_proof_request(
            &self.db,
            user_id,
            circuit_id,
            &witness.input_hash,
            &witness.public_inputs,
        )
        .await?;

        Ok(request)
    }

    pub async fn process_request(&self, request_id: Uuid) -> Result<(), AppError> {
        db::proof_requests::update_proof_status(
            &self.db,
            request_id,
            &ProofStatus::Generating,
            None,
            None,
        )
        .await?;

        let request = db::proof_requests::get_proof_request(&self.db, request_id).await?;

        match self.generate_proof(&request).await {
            Ok(proof_data) => {
                db::proof_requests::update_proof_status(
                    &self.db,
                    request_id,
                    &ProofStatus::Completed,
                    Some(&proof_data),
                    None,
                )
                .await?;

                let user_id = request.user_id.parse::<Uuid>()
                    .map_err(|_| AppError::InternalError("Invalid user_id".into()))?;
                let notifier = crate::services::notification::NotificationService::new(self.db.clone());
                let _ = notifier.notify_proof_completed(user_id, &request.id).await;
            }
            Err(e) => {
                db::proof_requests::update_proof_status(
                    &self.db,
                    request_id,
                    &ProofStatus::Failed,
                    None,
                    Some(&e.to_string()),
                )
                .await?;

                let user_id = request.user_id.parse::<Uuid>()
                    .map_err(|_| AppError::InternalError("Invalid user_id".into()))?;
                let notifier = crate::services::notification::NotificationService::new(self.db.clone());
                let _ = notifier.notify_proof_failed(user_id, &request.id, &e.to_string()).await;
            }
        }

        Ok(())
    }

    pub async fn retry_request(&self, request_id: Uuid) -> Result<ProofRequest, AppError> {
        let request = db::proof_requests::get_proof_request(&self.db, request_id).await?;

        if !request.can_retry() {
            return Err(AppError::BadRequest(
                "Request cannot be retried (not failed or max retries reached)".into(),
            ));
        }

        let new_retries = db::proof_requests::increment_retry(&self.db, request_id).await?;
        tracing::info!(request_id = %request_id, retries = new_retries, "Retrying proof generation");

        let updated = db::proof_requests::get_proof_request(&self.db, request_id).await?;
        Ok(updated)
    }

    fn generate_witness(
        &self,
        circuit: &CircuitConfig,
        report: &CreditReport,
    ) -> Result<WitnessData, AppError> {
        let mut hasher = Sha256::new();

        let public_inputs = match circuit.circuit_id.as_str() {
            "credit_score_range_v1" => {
                let tier = crate::models::CreditTier::from_score(report.computed_score);
                let tier_index = match tier {
                    crate::models::CreditTier::Prime => 0u32,
                    crate::models::CreditTier::NearPrime => 1,
                    crate::models::CreditTier::Subprime => 2,
                    crate::models::CreditTier::DeepSubprime => 3,
                    crate::models::CreditTier::Unscored => 4,
                };
                vec![
                    tier_index.to_string(),
                    report.generated_at.to_string(),
                    report.user_id.clone(),
                ]
            }
            "income_threshold_v1" => {
                let above_threshold = if report.computed_score >= 670 { 1u32 } else { 0 };
                vec![
                    above_threshold.to_string(),
                    report.generated_at.to_string(),
                ]
            }
            "payment_history_v1" => {
                let payment_signals: Vec<&crate::models::FinancialSignal> = report
                    .raw_signals
                    .iter()
                    .filter(|s| matches!(s.signal_type, crate::models::SignalType::PaymentHistory))
                    .collect();

                let avg_payment = if payment_signals.is_empty() {
                    0.0
                } else {
                    payment_signals.iter().map(|s| s.value).sum::<f64>() / payment_signals.len() as f64
                };

                vec![
                    format!("{:.4}", avg_payment),
                    report.generated_at.to_string(),
                ]
            }
            _ => return Err(AppError::BadRequest("Unsupported circuit".into())),
        };

        for input in &public_inputs {
            hasher.update(input.as_bytes());
        }
        let input_hash = hex::encode(hasher.finalize());

        let private_inputs = vec![
            report.computed_score.to_le_bytes().to_vec(),
            report.confidence.to_le_bytes().to_vec(),
        ];

        Ok(WitnessData {
            private_inputs,
            public_inputs,
            input_hash,
        })
    }

    async fn generate_proof(&self, request: &ProofRequest) -> Result<String, AppError> {
        // Proof generation: in production this would call out to a prover
        // service (e.g., a Groth16 prover running in a TEE). For now we
        // simulate the computation by hashing the inputs.
        let mut hasher = Sha256::new();
        hasher.update(request.circuit_id.as_bytes());
        hasher.update(request.input_hash.as_bytes());
        for input in &request.public_inputs {
            hasher.update(input.as_bytes());
        }
        hasher.update(request.created_at.to_le_bytes());

        let proof_hash = hex::encode(hasher.finalize());

        // Simulate proof envelope: VK hash + public inputs commitment + proof bytes
        let proof_data = serde_json::json!({
            "protocol": "groth16",
            "curve": "bn254",
            "verification_key_hash": format!("vk_{}", &proof_hash[..16]),
            "public_inputs_commitment": format!("pi_{}", &proof_hash[16..32]),
            "proof": {
                "a": format!("0x{}", &proof_hash[..32]),
                "b": format!("0x{}", &proof_hash[..32]),
                "c": format!("0x{}", &proof_hash[..32]),
            }
        });

        Ok(proof_data.to_string())
    }
}

pub fn validate_proof_data(proof_data: &str) -> Result<(), AppError> {
    let parsed: serde_json::Value = serde_json::from_str(proof_data)
        .map_err(|_| AppError::BadRequest("Invalid proof data format".into()))?;

    let protocol = parsed.get("protocol").and_then(|v| v.as_str());
    if protocol != Some("groth16") {
        return Err(AppError::BadRequest("Only groth16 proofs are supported".into()));
    }

    let proof = parsed.get("proof").ok_or_else(|| {
        AppError::BadRequest("Missing proof object".into())
    })?;

    for field in &["a", "b", "c"] {
        if proof.get(*field).is_none() {
            return Err(AppError::BadRequest(format!("Missing proof field: {field}")));
        }
    }

    Ok(())
}

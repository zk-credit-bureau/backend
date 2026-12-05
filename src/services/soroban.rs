use serde::{Deserialize, Serialize};

use crate::error::AppError;

pub struct SorobanClient {
    rpc_url: String,
    contract_id: String,
    network_passphrase: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SorobanTransaction {
    pub tx_hash: String,
    pub status: SorobanTxStatus,
    pub result_xdr: Option<String>,
    pub ledger: Option<u64>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SorobanTxStatus {
    Pending,
    Success,
    Failed,
    NotFound,
}

#[derive(Debug, Serialize)]
pub struct SubmitProofParams {
    pub subject: String,
    pub tier: u32,
    pub score_commitment: String,
    pub proof_hash: String,
    pub proof_data: String,
    pub nonce: u64,
}

#[derive(Debug, Serialize)]
pub struct RegisterPoolParams {
    pub pool_id: String,
    pub base_ltv_bps: u32,
    pub liquidation_threshold_bps: u32,
    pub tier_boosts: TierBoosts,
}

#[derive(Debug, Serialize)]
pub struct TierBoosts {
    pub prime: u32,
    pub near_prime: u32,
    pub subprime: u32,
    pub deep_subprime: u32,
    pub unscored: u32,
}

#[derive(Debug, Deserialize)]
pub struct OnChainAttestation {
    pub subject: String,
    pub tier: u32,
    pub score_commitment: String,
    pub issued_at: u64,
    pub expires_at: u64,
    pub proof_hash: String,
    pub nonce: u64,
}

impl SorobanClient {
    pub fn new(rpc_url: &str, contract_id: &str, network_passphrase: &str) -> Self {
        Self {
            rpc_url: rpc_url.to_string(),
            contract_id: contract_id.to_string(),
            network_passphrase: network_passphrase.to_string(),
        }
    }

    pub async fn submit_proof(
        &self,
        caller_keypair: &str,
        params: &SubmitProofParams,
    ) -> Result<SorobanTransaction, AppError> {
        let tx_xdr = self.build_invoke_tx(
            caller_keypair,
            "verify_and_attest",
            &serde_json::to_value(params).unwrap(),
        )?;

        let simulated = self.simulate_transaction(&tx_xdr).await?;
        let prepared = self.prepare_transaction(&tx_xdr, &simulated)?;
        let signed = self.sign_transaction(&prepared, caller_keypair)?;
        let result = self.send_transaction(&signed).await?;

        Ok(result)
    }

    pub async fn get_attestation(
        &self,
        subject_address: &str,
    ) -> Result<Option<OnChainAttestation>, AppError> {
        let _params = serde_json::json!({
            "type": "Address",
            "value": subject_address,
        });

        // Query contract storage for attestation data
        tracing::info!(
            contract = %self.contract_id,
            subject = %subject_address,
            "Querying on-chain attestation"
        );

        // In production: call soroban RPC getContractData or invoke a view fn
        Ok(None)
    }

    pub async fn register_pool(
        &self,
        admin_keypair: &str,
        params: &RegisterPoolParams,
    ) -> Result<SorobanTransaction, AppError> {
        let tx_xdr = self.build_invoke_tx(
            admin_keypair,
            "register_pool",
            &serde_json::to_value(params).unwrap(),
        )?;

        let simulated = self.simulate_transaction(&tx_xdr).await?;
        let prepared = self.prepare_transaction(&tx_xdr, &simulated)?;
        let signed = self.sign_transaction(&prepared, admin_keypair)?;
        let result = self.send_transaction(&signed).await?;

        Ok(result)
    }

    pub async fn deposit(
        &self,
        caller_keypair: &str,
        pool_id: &str,
        amount: u64,
    ) -> Result<SorobanTransaction, AppError> {
        let params = serde_json::json!({
            "pool_id": pool_id,
            "amount": amount,
        });

        let tx_xdr = self.build_invoke_tx(caller_keypair, "deposit", &params)?;
        let simulated = self.simulate_transaction(&tx_xdr).await?;
        let prepared = self.prepare_transaction(&tx_xdr, &simulated)?;
        let signed = self.sign_transaction(&prepared, caller_keypair)?;
        self.send_transaction(&signed).await
    }

    pub async fn withdraw(
        &self,
        caller_keypair: &str,
        pool_id: &str,
        amount: u64,
    ) -> Result<SorobanTransaction, AppError> {
        let params = serde_json::json!({
            "pool_id": pool_id,
            "amount": amount,
        });

        let tx_xdr = self.build_invoke_tx(caller_keypair, "withdraw", &params)?;
        let simulated = self.simulate_transaction(&tx_xdr).await?;
        let prepared = self.prepare_transaction(&tx_xdr, &simulated)?;
        let signed = self.sign_transaction(&prepared, caller_keypair)?;
        self.send_transaction(&signed).await
    }

    pub async fn borrow(
        &self,
        caller_keypair: &str,
        pool_id: &str,
        amount: u64,
        collateral: u64,
    ) -> Result<SorobanTransaction, AppError> {
        let params = serde_json::json!({
            "pool_id": pool_id,
            "amount": amount,
            "collateral": collateral,
        });

        let tx_xdr = self.build_invoke_tx(caller_keypair, "borrow", &params)?;
        let simulated = self.simulate_transaction(&tx_xdr).await?;
        let prepared = self.prepare_transaction(&tx_xdr, &simulated)?;
        let signed = self.sign_transaction(&prepared, caller_keypair)?;
        self.send_transaction(&signed).await
    }

    pub async fn repay(
        &self,
        caller_keypair: &str,
        pool_id: &str,
        credit_line_id: &str,
        amount: u64,
    ) -> Result<SorobanTransaction, AppError> {
        let params = serde_json::json!({
            "pool_id": pool_id,
            "credit_line_id": credit_line_id,
            "amount": amount,
        });

        let tx_xdr = self.build_invoke_tx(caller_keypair, "repay", &params)?;
        let simulated = self.simulate_transaction(&tx_xdr).await?;
        let prepared = self.prepare_transaction(&tx_xdr, &simulated)?;
        let signed = self.sign_transaction(&prepared, caller_keypair)?;
        self.send_transaction(&signed).await
    }

    pub async fn get_transaction_status(
        &self,
        tx_hash: &str,
    ) -> Result<SorobanTransaction, AppError> {
        tracing::info!(tx_hash = %tx_hash, rpc = %self.rpc_url, "Polling transaction status");

        // In production: call soroban RPC getTransaction
        Ok(SorobanTransaction {
            tx_hash: tx_hash.to_string(),
            status: SorobanTxStatus::Pending,
            result_xdr: None,
            ledger: None,
        })
    }

    fn build_invoke_tx(
        &self,
        _caller_keypair: &str,
        method: &str,
        params: &serde_json::Value,
    ) -> Result<String, AppError> {
        // Build Soroban contract invocation transaction XDR
        // In production: construct TransactionBuilder → invokeContractFunction
        let tx_placeholder = format!(
            "invoke:{}:{}:{}",
            self.contract_id,
            method,
            serde_json::to_string(params).unwrap_or_default()
        );
        Ok(hex::encode(tx_placeholder.as_bytes()))
    }

    async fn simulate_transaction(&self, tx_xdr: &str) -> Result<String, AppError> {
        tracing::debug!(rpc = %self.rpc_url, "Simulating transaction");
        // In production: POST to soroban RPC simulateTransaction
        Ok(format!("sim_{}", &tx_xdr[..32.min(tx_xdr.len())]))
    }

    fn prepare_transaction(
        &self,
        tx_xdr: &str,
        simulation_result: &str,
    ) -> Result<String, AppError> {
        // Apply simulation footprint and resource fees to transaction
        Ok(format!("{}:{}", tx_xdr, simulation_result))
    }

    fn sign_transaction(
        &self,
        prepared_xdr: &str,
        _keypair: &str,
    ) -> Result<String, AppError> {
        // Sign transaction with ed25519 keypair
        Ok(format!("signed_{}", prepared_xdr))
    }

    async fn send_transaction(
        &self,
        signed_xdr: &str,
    ) -> Result<SorobanTransaction, AppError> {
        tracing::info!(rpc = %self.rpc_url, "Submitting transaction to Soroban");

        // In production: POST to soroban RPC sendTransaction, poll getTransaction
        let mut hasher = sha2::Sha256::new();
        use sha2::Digest;
        hasher.update(signed_xdr.as_bytes());
        let hash = hex::encode(hasher.finalize());

        Ok(SorobanTransaction {
            tx_hash: hash,
            status: SorobanTxStatus::Pending,
            result_xdr: None,
            ledger: None,
        })
    }
}

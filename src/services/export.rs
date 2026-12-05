use chrono::{DateTime, Utc};
use serde::Serialize;
use uuid::Uuid;

use crate::models::attestation::CreditTier;

#[derive(Debug, Serialize)]
pub struct CreditReportExport {
    pub export_id: String,
    pub generated_at: DateTime<Utc>,
    pub format: ExportFormat,
    pub user: ExportUserSummary,
    pub current_attestation: Option<ExportAttestation>,
    pub score_history: Vec<ExportScoreEntry>,
    pub credit_lines: Vec<ExportCreditLine>,
    pub transactions: Vec<ExportTransaction>,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    Json,
    Csv,
}

#[derive(Debug, Serialize)]
pub struct ExportUserSummary {
    pub user_id: Uuid,
    pub stellar_address: String,
    pub member_since: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct ExportAttestation {
    pub tier: CreditTier,
    pub score_commitment: String,
    pub issued_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub proof_hash: String,
    pub on_chain_tx: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ExportScoreEntry {
    pub date: DateTime<Utc>,
    pub tier: CreditTier,
    pub score_commitment: String,
}

#[derive(Debug, Serialize)]
pub struct ExportCreditLine {
    pub pool_name: String,
    pub principal: String,
    pub interest_rate_bps: u32,
    pub outstanding_balance: String,
    pub health_factor: f64,
    pub opened_at: DateTime<Utc>,
    pub status: String,
}

#[derive(Debug, Serialize)]
pub struct ExportTransaction {
    pub tx_type: String,
    pub amount: String,
    pub asset: String,
    pub tx_hash: Option<String>,
    pub status: String,
    pub timestamp: DateTime<Utc>,
}

pub struct ExportService;

impl ExportService {
    pub fn generate_credit_report_json(
        user_id: Uuid,
        stellar_address: &str,
        member_since: DateTime<Utc>,
    ) -> CreditReportExport {
        CreditReportExport {
            export_id: Uuid::new_v4().to_string(),
            generated_at: Utc::now(),
            format: ExportFormat::Json,
            user: ExportUserSummary {
                user_id,
                stellar_address: stellar_address.to_string(),
                member_since,
            },
            current_attestation: None,
            score_history: Vec::new(),
            credit_lines: Vec::new(),
            transactions: Vec::new(),
        }
    }

    pub fn to_csv(report: &CreditReportExport) -> String {
        let mut csv = String::new();

        csv.push_str("section,field,value\n");
        csv.push_str(&format!(
            "meta,export_id,{}\n",
            report.export_id
        ));
        csv.push_str(&format!(
            "meta,generated_at,{}\n",
            report.generated_at.to_rfc3339()
        ));
        csv.push_str(&format!(
            "user,user_id,{}\n",
            report.user.user_id
        ));
        csv.push_str(&format!(
            "user,stellar_address,{}\n",
            report.user.stellar_address
        ));
        csv.push_str(&format!(
            "user,member_since,{}\n",
            report.user.member_since.to_rfc3339()
        ));

        if let Some(ref att) = report.current_attestation {
            csv.push_str(&format!(
                "attestation,tier,{:?}\n",
                att.tier
            ));
            csv.push_str(&format!(
                "attestation,issued_at,{}\n",
                att.issued_at.to_rfc3339()
            ));
            csv.push_str(&format!(
                "attestation,expires_at,{}\n",
                att.expires_at.to_rfc3339()
            ));
        }

        if !report.credit_lines.is_empty() {
            csv.push_str("\npool_name,principal,interest_rate_bps,outstanding,health_factor,opened_at,status\n");
            for cl in &report.credit_lines {
                csv.push_str(&format!(
                    "{},{},{},{},{:.4},{},{}\n",
                    cl.pool_name,
                    cl.principal,
                    cl.interest_rate_bps,
                    cl.outstanding_balance,
                    cl.health_factor,
                    cl.opened_at.to_rfc3339(),
                    cl.status,
                ));
            }
        }

        if !report.transactions.is_empty() {
            csv.push_str("\ntx_type,amount,asset,tx_hash,status,timestamp\n");
            for tx in &report.transactions {
                csv.push_str(&format!(
                    "{},{},{},{},{},{}\n",
                    tx.tx_type,
                    tx.amount,
                    tx.asset,
                    tx.tx_hash.as_deref().unwrap_or(""),
                    tx.status,
                    tx.timestamp.to_rfc3339(),
                ));
            }
        }

        csv
    }
}

use sqlx::PgPool;
use uuid::Uuid;

use crate::db;
use crate::error::AppError;
use crate::models::NotificationKind;

pub struct NotificationService {
    db: PgPool,
}

impl NotificationService {
    pub fn new(db: PgPool) -> Self {
        Self { db }
    }

    pub async fn notify_attestation_issued(
        &self,
        user_id: Uuid,
        tier: &str,
        attestation_id: &str,
    ) -> Result<(), AppError> {
        db::notifications::create_notification(
            &self.db,
            user_id,
            &NotificationKind::AttestationIssued,
            "Credit Attestation Issued",
            &format!("Your credit attestation has been issued with tier: {tier}"),
            Some(&format!("/attestations/{attestation_id}")),
        )
        .await?;
        Ok(())
    }

    pub async fn notify_proof_completed(
        &self,
        user_id: Uuid,
        proof_id: &str,
    ) -> Result<(), AppError> {
        db::notifications::create_notification(
            &self.db,
            user_id,
            &NotificationKind::ProofCompleted,
            "Proof Generation Complete",
            "Your zero-knowledge proof has been successfully generated and is ready for submission.",
            Some(&format!("/proofs/{proof_id}")),
        )
        .await?;
        Ok(())
    }

    pub async fn notify_proof_failed(
        &self,
        user_id: Uuid,
        proof_id: &str,
        reason: &str,
    ) -> Result<(), AppError> {
        db::notifications::create_notification(
            &self.db,
            user_id,
            &NotificationKind::ProofFailed,
            "Proof Generation Failed",
            &format!("Your proof generation failed: {reason}. You may retry the request."),
            Some(&format!("/proofs/{proof_id}")),
        )
        .await?;
        Ok(())
    }

    pub async fn notify_score_updated(
        &self,
        user_id: Uuid,
        new_score: u32,
        change: i32,
    ) -> Result<(), AppError> {
        let direction = if change > 0 { "increased" } else { "decreased" };
        let body = format!(
            "Your credit score has {direction} by {} points to {new_score}.",
            change.abs()
        );
        db::notifications::create_notification(
            &self.db,
            user_id,
            &NotificationKind::ScoreUpdated,
            "Credit Score Updated",
            &body,
            Some("/credit/score"),
        )
        .await?;
        Ok(())
    }

    pub async fn notify_credit_line_at_risk(
        &self,
        user_id: Uuid,
        credit_line_id: &str,
        health_factor: f64,
    ) -> Result<(), AppError> {
        db::notifications::create_notification(
            &self.db,
            user_id,
            &NotificationKind::CreditLineAtRisk,
            "Credit Line At Risk",
            &format!(
                "Your credit line health factor has dropped to {health_factor:.2}. Consider adding collateral or repaying to avoid liquidation."
            ),
            Some(&format!("/credit-lines/{credit_line_id}")),
        )
        .await?;
        Ok(())
    }

    pub async fn notify_liquidation_warning(
        &self,
        user_id: Uuid,
        credit_line_id: &str,
    ) -> Result<(), AppError> {
        db::notifications::create_notification(
            &self.db,
            user_id,
            &NotificationKind::LiquidationWarning,
            "Liquidation Warning",
            "Your credit line is approaching liquidation. Immediate action required.",
            Some(&format!("/credit-lines/{credit_line_id}")),
        )
        .await?;
        Ok(())
    }

    pub async fn notify_dispute_filed(
        &self,
        subject_user_id: Uuid,
        dispute_id: &str,
    ) -> Result<(), AppError> {
        db::notifications::create_notification(
            &self.db,
            subject_user_id,
            &NotificationKind::DisputeFiled,
            "Dispute Filed Against Your Attestation",
            "A dispute has been filed against one of your credit attestations. We will review the claim.",
            Some(&format!("/disputes/{dispute_id}")),
        )
        .await?;
        Ok(())
    }

    pub async fn notify_dispute_resolved(
        &self,
        user_id: Uuid,
        dispute_id: &str,
        outcome: &str,
    ) -> Result<(), AppError> {
        db::notifications::create_notification(
            &self.db,
            user_id,
            &NotificationKind::DisputeResolved,
            "Dispute Resolved",
            &format!("Your dispute has been resolved with outcome: {outcome}"),
            Some(&format!("/disputes/{dispute_id}")),
        )
        .await?;
        Ok(())
    }
}

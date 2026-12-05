use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct EmailConfig {
    pub smtp_host: String,
    pub smtp_port: u16,
    pub from_address: String,
    pub from_name: String,
    pub api_key: Option<String>,
}

impl EmailConfig {
    pub fn from_env() -> Option<Self> {
        let host = std::env::var("SMTP_HOST").ok()?;
        Some(Self {
            smtp_host: host,
            smtp_port: std::env::var("SMTP_PORT")
                .ok()
                .and_then(|p| p.parse().ok())
                .unwrap_or(587),
            from_address: std::env::var("EMAIL_FROM_ADDRESS")
                .unwrap_or_else(|_| "noreply@zkcreditbureau.io".into()),
            from_name: std::env::var("EMAIL_FROM_NAME")
                .unwrap_or_else(|_| "ZK Credit Bureau".into()),
            api_key: std::env::var("SENDGRID_API_KEY").ok(),
        })
    }
}

#[derive(Debug, Clone, Serialize)]
pub enum EmailTemplate {
    AttestationExpiring {
        user_name: String,
        tier: String,
        expires_in_days: u32,
        renew_url: String,
    },
    AttestationExpired {
        user_name: String,
        previous_tier: String,
        renew_url: String,
    },
    LiquidationWarning {
        user_name: String,
        pool_name: String,
        health_factor: f64,
        required_collateral: String,
        topup_url: String,
    },
    LiquidationExecuted {
        user_name: String,
        pool_name: String,
        debt_repaid: String,
        collateral_seized: String,
        remaining_debt: String,
    },
    DisputeFiled {
        user_name: String,
        dispute_id: String,
        subject_address: String,
        reason: String,
    },
    DisputeResolved {
        user_name: String,
        dispute_id: String,
        outcome: String,
        details: String,
    },
    ProofGenerated {
        user_name: String,
        proof_id: String,
        tier: String,
        dashboard_url: String,
    },
    WelcomeEmail {
        user_name: String,
        stellar_address: String,
        dashboard_url: String,
    },
}

impl EmailTemplate {
    pub fn subject(&self) -> &str {
        match self {
            Self::AttestationExpiring { .. } => "Your credit attestation is expiring soon",
            Self::AttestationExpired { .. } => "Your credit attestation has expired",
            Self::LiquidationWarning { .. } => "Liquidation warning: health factor low",
            Self::LiquidationExecuted { .. } => "Your position has been liquidated",
            Self::DisputeFiled { .. } => "A dispute has been filed",
            Self::DisputeResolved { .. } => "Dispute resolution update",
            Self::ProofGenerated { .. } => "Your ZK proof has been generated",
            Self::WelcomeEmail { .. } => "Welcome to ZK Credit Bureau",
        }
    }

    pub fn template_id(&self) -> &str {
        match self {
            Self::AttestationExpiring { .. } => "attestation_expiring",
            Self::AttestationExpired { .. } => "attestation_expired",
            Self::LiquidationWarning { .. } => "liquidation_warning",
            Self::LiquidationExecuted { .. } => "liquidation_executed",
            Self::DisputeFiled { .. } => "dispute_filed",
            Self::DisputeResolved { .. } => "dispute_resolved",
            Self::ProofGenerated { .. } => "proof_generated",
            Self::WelcomeEmail { .. } => "welcome",
        }
    }
}

pub struct EmailService {
    config: EmailConfig,
}

impl EmailService {
    pub fn new(config: EmailConfig) -> Self {
        Self { config }
    }

    pub async fn send(
        &self,
        to_address: &str,
        template: &EmailTemplate,
    ) -> Result<(), EmailError> {
        let payload = SendGridPayload {
            personalizations: vec![Personalization {
                to: vec![EmailAddress {
                    email: to_address.to_string(),
                }],
                dynamic_template_data: serde_json::to_value(template)
                    .map_err(|_| EmailError::SerializationFailed)?,
            }],
            from: EmailAddress {
                email: self.config.from_address.clone(),
            },
            subject: template.subject().to_string(),
            template_id: template.template_id().to_string(),
        };

        let api_key = self
            .config
            .api_key
            .as_ref()
            .ok_or(EmailError::NotConfigured)?;

        tracing::info!(
            to = to_address,
            template = template.template_id(),
            "Sending email notification"
        );

        // In production this would make an HTTP request to SendGrid.
        // For now we log and validate the payload structure.
        let _payload_json = serde_json::to_string(&payload)
            .map_err(|_| EmailError::SerializationFailed)?;

        if api_key.is_empty() {
            return Err(EmailError::NotConfigured);
        }

        Ok(())
    }

    pub async fn send_batch(
        &self,
        recipients: &[(&str, &EmailTemplate)],
    ) -> HashMap<String, Result<(), EmailError>> {
        let mut results = HashMap::new();
        for (to, template) in recipients {
            let result = self.send(to, template).await;
            results.insert(to.to_string(), result);
        }
        results
    }
}

#[derive(Debug)]
pub enum EmailError {
    NotConfigured,
    SerializationFailed,
    SendFailed(String),
    RateLimited,
}

impl std::fmt::Display for EmailError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotConfigured => write!(f, "Email service not configured"),
            Self::SerializationFailed => write!(f, "Failed to serialize email template"),
            Self::SendFailed(msg) => write!(f, "Failed to send email: {}", msg),
            Self::RateLimited => write!(f, "Email rate limit exceeded"),
        }
    }
}

#[derive(Serialize)]
struct SendGridPayload {
    personalizations: Vec<Personalization>,
    from: EmailAddress,
    subject: String,
    template_id: String,
}

#[derive(Serialize)]
struct Personalization {
    to: Vec<EmailAddress>,
    dynamic_template_data: serde_json::Value,
}

#[derive(Serialize)]
struct EmailAddress {
    email: String,
}

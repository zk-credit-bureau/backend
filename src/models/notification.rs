use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Notification {
    pub id: String,
    pub user_id: String,
    pub kind: NotificationKind,
    pub title: String,
    pub body: String,
    pub read: bool,
    pub action_url: Option<String>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum NotificationKind {
    AttestationIssued,
    AttestationExpiring,
    AttestationRevoked,
    ProofCompleted,
    ProofFailed,
    CreditLineOpened,
    CreditLineAtRisk,
    LiquidationWarning,
    DisputeFiled,
    DisputeResolved,
    ScoreUpdated,
    SystemAnnouncement,
}

impl Notification {
    pub fn is_urgent(&self) -> bool {
        matches!(
            self.kind,
            NotificationKind::CreditLineAtRisk
                | NotificationKind::LiquidationWarning
                | NotificationKind::AttestationRevoked
        )
    }
}

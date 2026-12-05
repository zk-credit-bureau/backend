use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload")]
pub enum ClientMessage {
    #[serde(rename = "subscribe")]
    Subscribe(SubscribePayload),
    #[serde(rename = "unsubscribe")]
    Unsubscribe(UnsubscribePayload),
    #[serde(rename = "ping")]
    Ping,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubscribePayload {
    pub channel: Channel,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnsubscribePayload {
    pub channel: Channel,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(tag = "kind", content = "id")]
pub enum Channel {
    #[serde(rename = "proof_updates")]
    ProofUpdates(Uuid),
    #[serde(rename = "pool_stats")]
    PoolStats(String),
    #[serde(rename = "attestation_changes")]
    AttestationChanges(String),
    #[serde(rename = "notifications")]
    Notifications,
    #[serde(rename = "credit_score")]
    CreditScore,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload")]
pub enum ServerMessage {
    #[serde(rename = "pong")]
    Pong,
    #[serde(rename = "subscribed")]
    Subscribed { channel: Channel },
    #[serde(rename = "unsubscribed")]
    Unsubscribed { channel: Channel },
    #[serde(rename = "error")]
    Error { message: String },
    #[serde(rename = "proof_update")]
    ProofUpdate(ProofUpdatePayload),
    #[serde(rename = "pool_update")]
    PoolUpdate(PoolUpdatePayload),
    #[serde(rename = "attestation_update")]
    AttestationUpdateMsg(AttestationUpdatePayload),
    #[serde(rename = "notification")]
    Notification(NotificationPayload),
    #[serde(rename = "score_update")]
    ScoreUpdate(ScoreUpdatePayload),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProofUpdatePayload {
    pub request_id: Uuid,
    pub status: String,
    pub proof_hash: Option<String>,
    pub error: Option<String>,
    pub timestamp: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PoolUpdatePayload {
    pub pool_id: String,
    pub total_deposits: String,
    pub total_borrows: String,
    pub utilization_bps: u32,
    pub apy_bps: u32,
    pub timestamp: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttestationUpdatePayload {
    pub subject: String,
    pub tier: String,
    pub action: String,
    pub tx_hash: Option<String>,
    pub timestamp: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotificationPayload {
    pub id: Uuid,
    pub kind: String,
    pub title: String,
    pub body: String,
    pub timestamp: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScoreUpdatePayload {
    pub new_score: u32,
    pub old_score: u32,
    pub tier: String,
    pub factors_changed: Vec<String>,
    pub timestamp: i64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serialize_client_subscribe() {
        let msg = ClientMessage::Subscribe(SubscribePayload {
            channel: Channel::Notifications,
        });
        let json = serde_json::to_string(&msg).unwrap();
        assert!(json.contains("subscribe"));
        assert!(json.contains("notifications"));
    }

    #[test]
    fn deserialize_client_ping() {
        let json = r#"{"type":"ping"}"#;
        let msg: ClientMessage = serde_json::from_str(json).unwrap();
        assert!(matches!(msg, ClientMessage::Ping));
    }

    #[test]
    fn serialize_server_proof_update() {
        let msg = ServerMessage::ProofUpdate(ProofUpdatePayload {
            request_id: Uuid::nil(),
            status: "completed".to_string(),
            proof_hash: Some("abc123".to_string()),
            error: None,
            timestamp: 1700000000,
        });
        let json = serde_json::to_string(&msg).unwrap();
        assert!(json.contains("proof_update"));
        assert!(json.contains("completed"));
    }
}

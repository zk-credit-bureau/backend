use std::sync::Arc;
use tokio::sync::mpsc;
use uuid::Uuid;

use super::hub::ConnectionHub;
use super::messages::*;

#[derive(Debug, Clone)]
pub enum BroadcastEvent {
    ProofCompleted {
        user_id: Uuid,
        request_id: Uuid,
        status: String,
        proof_hash: Option<String>,
    },
    ProofFailed {
        user_id: Uuid,
        request_id: Uuid,
        error: String,
    },
    PoolStatsUpdated {
        pool_id: String,
        total_deposits: String,
        total_borrows: String,
        utilization_bps: u32,
        apy_bps: u32,
    },
    AttestationChanged {
        subject: String,
        tier: String,
        action: String,
        tx_hash: Option<String>,
    },
    CreditScoreChanged {
        user_id: Uuid,
        new_score: u32,
        old_score: u32,
        tier: String,
        factors_changed: Vec<String>,
    },
    UserNotification {
        user_id: Uuid,
        notification_id: Uuid,
        kind: String,
        title: String,
        body: String,
    },
}

pub struct Broadcaster {
    hub: Arc<ConnectionHub>,
    rx: mpsc::UnboundedReceiver<BroadcastEvent>,
}

#[derive(Clone)]
pub struct BroadcastSender {
    tx: mpsc::UnboundedSender<BroadcastEvent>,
}

impl BroadcastSender {
    pub fn send(&self, event: BroadcastEvent) {
        let _ = self.tx.send(event);
    }
}

pub fn create_broadcaster(hub: Arc<ConnectionHub>) -> (Broadcaster, BroadcastSender) {
    let (tx, rx) = mpsc::unbounded_channel();
    (Broadcaster { hub, rx }, BroadcastSender { tx })
}

impl Broadcaster {
    pub async fn run(mut self) {
        tracing::info!("WebSocket broadcaster started");
        while let Some(event) = self.rx.recv().await {
            self.handle_event(event).await;
        }
        tracing::info!("WebSocket broadcaster stopped");
    }

    async fn handle_event(&self, event: BroadcastEvent) {
        let now = chrono::Utc::now().timestamp();

        match event {
            BroadcastEvent::ProofCompleted {
                user_id,
                request_id,
                status,
                proof_hash,
            } => {
                let channel = Channel::ProofUpdates(request_id);
                let msg = ServerMessage::ProofUpdate(ProofUpdatePayload {
                    request_id,
                    status,
                    proof_hash,
                    error: None,
                    timestamp: now,
                });
                self.hub.broadcast_to_channel(&channel, msg.clone()).await;
                self.hub.send_to_user(&user_id, msg).await;
            }
            BroadcastEvent::ProofFailed {
                user_id,
                request_id,
                error,
            } => {
                let channel = Channel::ProofUpdates(request_id);
                let msg = ServerMessage::ProofUpdate(ProofUpdatePayload {
                    request_id,
                    status: "failed".to_string(),
                    proof_hash: None,
                    error: Some(error),
                    timestamp: now,
                });
                self.hub.broadcast_to_channel(&channel, msg.clone()).await;
                self.hub.send_to_user(&user_id, msg).await;
            }
            BroadcastEvent::PoolStatsUpdated {
                pool_id,
                total_deposits,
                total_borrows,
                utilization_bps,
                apy_bps,
            } => {
                let channel = Channel::PoolStats(pool_id.clone());
                let msg = ServerMessage::PoolUpdate(PoolUpdatePayload {
                    pool_id,
                    total_deposits,
                    total_borrows,
                    utilization_bps,
                    apy_bps,
                    timestamp: now,
                });
                self.hub.broadcast_to_channel(&channel, msg).await;
            }
            BroadcastEvent::AttestationChanged {
                subject,
                tier,
                action,
                tx_hash,
            } => {
                let channel = Channel::AttestationChanges(subject.clone());
                let msg = ServerMessage::AttestationUpdateMsg(AttestationUpdatePayload {
                    subject,
                    tier,
                    action,
                    tx_hash,
                    timestamp: now,
                });
                self.hub.broadcast_to_channel(&channel, msg).await;
            }
            BroadcastEvent::CreditScoreChanged {
                user_id,
                new_score,
                old_score,
                tier,
                factors_changed,
            } => {
                let msg = ServerMessage::ScoreUpdate(ScoreUpdatePayload {
                    new_score,
                    old_score,
                    tier,
                    factors_changed,
                    timestamp: now,
                });
                self.hub.send_to_user(&user_id, msg).await;
            }
            BroadcastEvent::UserNotification {
                user_id,
                notification_id,
                kind,
                title,
                body,
            } => {
                let msg = ServerMessage::Notification(NotificationPayload {
                    id: notification_id,
                    kind,
                    title,
                    body,
                    timestamp: now,
                });
                self.hub.send_to_user(&user_id, msg).await;
            }
        }
    }
}

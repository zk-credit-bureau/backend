use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{mpsc, RwLock};
use uuid::Uuid;

use super::connection::WsConnection;
use super::messages::{Channel, ServerMessage};

pub type WsSender = mpsc::UnboundedSender<ServerMessage>;

struct ConnectionEntry {
    conn: WsConnection,
    sender: WsSender,
}

pub struct ConnectionHub {
    connections: Arc<RwLock<HashMap<Uuid, ConnectionEntry>>>,
    max_connections_per_user: usize,
}

impl ConnectionHub {
    pub fn new(max_connections_per_user: usize) -> Self {
        Self {
            connections: Arc::new(RwLock::new(HashMap::new())),
            max_connections_per_user,
        }
    }

    pub async fn register(
        &self,
        conn: WsConnection,
        sender: WsSender,
    ) -> Result<Uuid, HubError> {
        let mut connections = self.connections.write().await;

        let user_conn_count = connections
            .values()
            .filter(|e| e.conn.user_id == conn.user_id)
            .count();

        if user_conn_count >= self.max_connections_per_user {
            return Err(HubError::TooManyConnections);
        }

        let id = conn.id;
        connections.insert(id, ConnectionEntry { conn, sender });
        tracing::info!(connection_id = %id, "WebSocket connection registered");
        Ok(id)
    }

    pub async fn unregister(&self, connection_id: &Uuid) {
        let mut connections = self.connections.write().await;
        if connections.remove(connection_id).is_some() {
            tracing::info!(connection_id = %connection_id, "WebSocket connection unregistered");
        }
    }

    pub async fn send_to_user(&self, user_id: &Uuid, message: ServerMessage) {
        let connections = self.connections.read().await;
        for entry in connections.values() {
            if entry.conn.user_id == *user_id {
                let _ = entry.sender.send(message.clone());
            }
        }
    }

    pub async fn send_to_connection(&self, connection_id: &Uuid, message: ServerMessage) {
        let connections = self.connections.read().await;
        if let Some(entry) = connections.get(connection_id) {
            let _ = entry.sender.send(message);
        }
    }

    pub async fn broadcast_to_channel(&self, channel: &Channel, message: ServerMessage) {
        let connections = self.connections.read().await;
        for entry in connections.values() {
            if entry.conn.is_subscribed(channel) {
                let _ = entry.sender.send(message.clone());
            }
        }
    }

    pub async fn broadcast_all(&self, message: ServerMessage) {
        let connections = self.connections.read().await;
        for entry in connections.values() {
            let _ = entry.sender.send(message.clone());
        }
    }

    pub async fn subscribe(
        &self,
        connection_id: &Uuid,
        channel: Channel,
    ) -> Result<(), HubError> {
        let mut connections = self.connections.write().await;
        let entry = connections
            .get_mut(connection_id)
            .ok_or(HubError::ConnectionNotFound)?;

        if entry.conn.subscription_count()
            >= super::connection::MAX_SUBSCRIPTIONS_PER_CONNECTION
        {
            return Err(HubError::TooManySubscriptions);
        }

        entry.conn.subscribe(channel);
        Ok(())
    }

    pub async fn unsubscribe(
        &self,
        connection_id: &Uuid,
        channel: &Channel,
    ) -> Result<(), HubError> {
        let mut connections = self.connections.write().await;
        let entry = connections
            .get_mut(connection_id)
            .ok_or(HubError::ConnectionNotFound)?;

        entry.conn.unsubscribe(channel);
        Ok(())
    }

    pub async fn cleanup_stale(&self) {
        let mut connections = self.connections.write().await;
        let stale_ids: Vec<Uuid> = connections
            .iter()
            .filter(|(_, entry)| {
                entry
                    .conn
                    .is_stale(super::connection::STALE_CONNECTION_TIMEOUT_SECS)
            })
            .map(|(id, _)| *id)
            .collect();

        for id in &stale_ids {
            connections.remove(id);
            tracing::info!(connection_id = %id, "Cleaned up stale WebSocket connection");
        }
    }

    pub async fn active_connection_count(&self) -> usize {
        self.connections.read().await.len()
    }

    pub async fn user_connection_count(&self, user_id: &Uuid) -> usize {
        self.connections
            .read()
            .await
            .values()
            .filter(|e| e.conn.user_id == *user_id)
            .count()
    }
}

#[derive(Debug)]
pub enum HubError {
    TooManyConnections,
    TooManySubscriptions,
    ConnectionNotFound,
}

impl std::fmt::Display for HubError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HubError::TooManyConnections => write!(f, "Too many connections for this user"),
            HubError::TooManySubscriptions => write!(f, "Too many subscriptions per connection"),
            HubError::ConnectionNotFound => write!(f, "Connection not found"),
        }
    }
}

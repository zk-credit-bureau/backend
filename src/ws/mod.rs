pub mod broadcaster;
pub mod connection;
pub mod handler;
pub mod hub;
pub mod messages;

use std::sync::Arc;
use std::time::Duration;

use hub::ConnectionHub;

pub const MAX_CONNECTIONS_PER_USER: usize = 5;

pub fn create_hub() -> Arc<ConnectionHub> {
    Arc::new(ConnectionHub::new(MAX_CONNECTIONS_PER_USER))
}

pub fn spawn_heartbeat_cleanup(hub: Arc<ConnectionHub>) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(
            connection::HEARTBEAT_INTERVAL_SECS,
        ));
        loop {
            interval.tick().await;
            hub.cleanup_stale().await;
            let count = hub.active_connection_count().await;
            if count > 0 {
                tracing::debug!(active_connections = count, "WebSocket heartbeat tick");
            }
        }
    });
}

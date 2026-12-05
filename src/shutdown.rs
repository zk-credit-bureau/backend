use std::sync::Arc;
use tokio::sync::watch;

use crate::ws::hub::ConnectionHub;

pub struct ShutdownCoordinator {
    job_shutdown: Option<watch::Sender<bool>>,
    ws_hub: Arc<ConnectionHub>,
    db: sqlx::PgPool,
}

impl ShutdownCoordinator {
    pub fn new(
        ws_hub: Arc<ConnectionHub>,
        db: sqlx::PgPool,
    ) -> Self {
        Self {
            job_shutdown: None,
            ws_hub,
            db,
        }
    }

    pub fn with_job_shutdown(mut self, sender: watch::Sender<bool>) -> Self {
        self.job_shutdown = Some(sender);
        self
    }

    pub async fn shutdown(self) {
        tracing::info!("Initiating graceful shutdown...");

        if let Some(sender) = self.job_shutdown {
            tracing::info!("Stopping background jobs...");
            let _ = sender.send(true);
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        }

        tracing::info!("Closing WebSocket connections...");
        let ws_count = self.ws_hub.active_connection_count().await;
        if ws_count > 0 {
            tracing::info!(count = ws_count, "Draining active WebSocket connections");
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        }

        tracing::info!("Closing database pool...");
        self.db.close().await;

        tracing::info!("Graceful shutdown complete");
    }
}

pub async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("Failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("Failed to install SIGTERM handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {
            tracing::info!("Received Ctrl+C, shutting down...");
        }
        _ = terminate => {
            tracing::info!("Received SIGTERM, shutting down...");
        }
    }
}

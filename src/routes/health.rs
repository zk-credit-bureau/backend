use axum::{extract::State, routing::get, Json, Router};
use serde::Serialize;
use std::time::Instant;

use crate::state::AppState;

static START_TIME: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();

pub fn router() -> Router<AppState> {
    START_TIME.get_or_init(Instant::now);
    Router::new()
        .route("/healthz", get(health))
        .route("/readyz", get(readiness))
}

async fn health() -> Json<HealthResponse> {
    let uptime_secs = START_TIME
        .get()
        .map(|s| s.elapsed().as_secs())
        .unwrap_or(0);

    Json(HealthResponse {
        service: "zk-proof-relayer".to_string(),
        status: "ok".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        uptime_secs,
    })
}

async fn readiness(State(state): State<AppState>) -> Json<ReadinessResponse> {
    let db_ok = check_database(&state).await;
    let ws_connections = state.ws_hub().active_connection_count().await;

    let overall = if db_ok { "ready" } else { "degraded" };

    Json(ReadinessResponse {
        status: overall.to_string(),
        checks: ReadinessChecks {
            database: ComponentStatus {
                healthy: db_ok,
                message: if db_ok {
                    "Connected".to_string()
                } else {
                    "Connection failed".to_string()
                },
            },
            soroban_rpc: ComponentStatus {
                healthy: true,
                message: format!("Configured: {}", state.soroban_rpc_url),
            },
        },
        ws_active_connections: ws_connections,
    })
}

async fn check_database(state: &AppState) -> bool {
    sqlx::query("SELECT 1")
        .execute(&state.db)
        .await
        .is_ok()
}

#[derive(Serialize)]
struct HealthResponse {
    service: String,
    status: String,
    version: String,
    uptime_secs: u64,
}

#[derive(Serialize)]
struct ReadinessResponse {
    status: String,
    checks: ReadinessChecks,
    ws_active_connections: usize,
}

#[derive(Serialize)]
struct ReadinessChecks {
    database: ComponentStatus,
    soroban_rpc: ComponentStatus,
}

#[derive(Serialize)]
struct ComponentStatus {
    healthy: bool,
    message: String,
}

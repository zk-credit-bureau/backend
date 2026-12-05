use axum::{extract::State, routing::get, Json, Router};
use serde::Serialize;
use std::time::Instant;

use crate::state::AppState;

#[derive(Serialize)]
pub struct DeepHealthResponse {
    pub status: HealthStatus,
    pub version: &'static str,
    pub uptime_secs: u64,
    pub checks: HealthChecks,
}

#[derive(Serialize)]
#[serde(rename_all = "lowercase")]
pub enum HealthStatus {
    Healthy,
    Degraded,
    Unhealthy,
}

#[derive(Serialize)]
pub struct HealthChecks {
    pub database: ComponentHealth,
    pub soroban_rpc: ComponentHealth,
    pub cache: ComponentHealth,
}

#[derive(Serialize)]
pub struct ComponentHealth {
    pub status: HealthStatus,
    pub latency_ms: u64,
    pub message: Option<String>,
}

static START_TIME: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();

pub fn record_start_time() {
    START_TIME.get_or_init(Instant::now);
}

pub fn router() -> Router<AppState> {
    Router::new().route("/health/deep", get(deep_health))
}

async fn deep_health(State(state): State<AppState>) -> Json<DeepHealthResponse> {
    let uptime = START_TIME
        .get()
        .map(|s| s.elapsed().as_secs())
        .unwrap_or(0);

    let db_health = check_database(&state).await;
    let soroban_health = check_soroban_rpc(&state).await;
    let cache_health = ComponentHealth {
        status: HealthStatus::Healthy,
        latency_ms: 0,
        message: None,
    };

    let overall = match (&db_health.status, &soroban_health.status) {
        (HealthStatus::Healthy, HealthStatus::Healthy) => HealthStatus::Healthy,
        (HealthStatus::Unhealthy, _) | (_, HealthStatus::Unhealthy) => HealthStatus::Unhealthy,
        _ => HealthStatus::Degraded,
    };

    Json(DeepHealthResponse {
        status: overall,
        version: env!("CARGO_PKG_VERSION"),
        uptime_secs: uptime,
        checks: HealthChecks {
            database: db_health,
            soroban_rpc: soroban_health,
            cache: cache_health,
        },
    })
}

async fn check_database(state: &AppState) -> ComponentHealth {
    let start = Instant::now();
    match sqlx::query("SELECT 1").execute(&state.db).await {
        Ok(_) => ComponentHealth {
            status: HealthStatus::Healthy,
            latency_ms: start.elapsed().as_millis() as u64,
            message: None,
        },
        Err(e) => ComponentHealth {
            status: HealthStatus::Unhealthy,
            latency_ms: start.elapsed().as_millis() as u64,
            message: Some(format!("Database ping failed: {}", e)),
        },
    }
}

async fn check_soroban_rpc(state: &AppState) -> ComponentHealth {
    let start = Instant::now();
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build();

    let client = match client {
        Ok(c) => c,
        Err(e) => {
            return ComponentHealth {
                status: HealthStatus::Unhealthy,
                latency_ms: start.elapsed().as_millis() as u64,
                message: Some(format!("HTTP client creation failed: {}", e)),
            };
        }
    };

    let body = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "getHealth",
    });

    match client
        .post(&state.soroban_rpc_url)
        .json(&body)
        .send()
        .await
    {
        Ok(resp) if resp.status().is_success() => ComponentHealth {
            status: HealthStatus::Healthy,
            latency_ms: start.elapsed().as_millis() as u64,
            message: None,
        },
        Ok(resp) => ComponentHealth {
            status: HealthStatus::Degraded,
            latency_ms: start.elapsed().as_millis() as u64,
            message: Some(format!("Soroban RPC returned status {}", resp.status())),
        },
        Err(e) => ComponentHealth {
            status: HealthStatus::Unhealthy,
            latency_ms: start.elapsed().as_millis() as u64,
            message: Some(format!("Soroban RPC unreachable: {}", e)),
        },
    }
}

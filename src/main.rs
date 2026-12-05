mod auth;
mod config;
mod db;
mod error;
mod middleware;
mod models;
mod routes;
mod services;
mod state;

use axum::Router;
use std::collections::HashMap;

use crate::middleware::rate_limit::{RateLimitConfig, RateLimitLayer};
use crate::middleware::request_id::RequestIdLayer;
use crate::middleware::logging::RequestLoggingLayer;
use crate::middleware::content_type::ContentTypeCheckLayer;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();
    let cfg = config::Config::from_env()?;

    let pool = db::create_pool(&cfg.database_url).await
        .expect("Failed to create database pool");

    let api_keys: HashMap<String, String> = cfg
        .api_keys
        .split(',')
        .filter_map(|pair| {
            let mut parts = pair.splitn(2, ':');
            Some((parts.next()?.to_string(), parts.next()?.to_string()))
        })
        .collect();

    let cors = middleware::cors::cors_layer(&cfg.cors_origins());

    let rate_limit = RateLimitLayer::new(RateLimitConfig {
        max_tokens: cfg.rate_limit_max_tokens,
        refill_rate: cfg.rate_limit_refill_rate,
        refill_interval_secs: cfg.rate_limit_interval_secs,
    });

    let state = state::AppState::new(
        pool,
        cfg.jwt_secret.clone(),
        cfg.soroban_rpc_url.clone(),
        api_keys,
    );

    let app = Router::new()
        .merge(routes::router())
        .with_state(state)
        .layer(cors)
        .layer(ContentTypeCheckLayer::new())
        .layer(RequestLoggingLayer::new())
        .layer(RequestIdLayer::new())
        .layer(rate_limit);

    tracing::info!("zk-proof-relayer listening on {}", cfg.bind_addr);
    let listener = tokio::net::TcpListener::bind(&cfg.bind_addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}

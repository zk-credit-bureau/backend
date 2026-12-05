mod auth;
mod config;
mod db;
mod error;
mod models;
mod routes;
mod services;
mod state;

use axum::Router;
use std::collections::HashMap;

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

    let state = state::AppState::new(
        pool,
        cfg.jwt_secret.clone(),
        cfg.soroban_rpc_url.clone(),
        api_keys,
    );

    let app = Router::new()
        .merge(routes::router())
        .with_state(state);

    tracing::info!("zk-proof-relayer listening on {}", cfg.bind_addr);
    let listener = tokio::net::TcpListener::bind(&cfg.bind_addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}

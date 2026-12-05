mod admin;
mod analytics;
mod auth;
mod credit;
mod disputes;
mod health;
mod metrics;
mod pools;
mod proofs;
mod users;
mod ws;

use axum::Router;

use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .merge(health::router())
        .merge(auth::router())
        .merge(users::router())
        .merge(credit::router())
        .merge(proofs::router())
        .merge(pools::router())
        .merge(disputes::router())
        .merge(admin::router())
        .merge(ws::router())
        .merge(metrics::router())
        .merge(analytics::router())
}

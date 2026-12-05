use axum::{routing::get, Router};

use crate::state::AppState;
use crate::ws::handler::ws_upgrade;

pub fn router() -> Router<AppState> {
    Router::new().route("/ws", get(ws_upgrade))
}

use std::collections::HashMap;
use std::sync::Arc;

use sqlx::PgPool;

use crate::auth::challenge::ChallengeStore;
use crate::ws::broadcaster::BroadcastSender;
use crate::ws::hub::ConnectionHub;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub jwt_secret: String,
    pub challenge_store: ChallengeStore,
    pub api_keys: Arc<HashMap<String, String>>,
    pub soroban_rpc_url: String,
    ws_hub: Arc<ConnectionHub>,
    broadcast_sender: Option<BroadcastSender>,
}

impl AppState {
    pub fn new(
        db: PgPool,
        jwt_secret: String,
        soroban_rpc_url: String,
        api_keys: HashMap<String, String>,
    ) -> Self {
        Self {
            db,
            jwt_secret,
            challenge_store: ChallengeStore::new(),
            api_keys: Arc::new(api_keys),
            soroban_rpc_url,
            ws_hub: crate::ws::create_hub(),
            broadcast_sender: None,
        }
    }

    pub fn with_broadcast_sender(mut self, sender: BroadcastSender) -> Self {
        self.broadcast_sender = Some(sender);
        self
    }

    pub fn ws_hub(&self) -> Arc<ConnectionHub> {
        self.ws_hub.clone()
    }

    pub fn broadcaster(&self) -> Option<&BroadcastSender> {
        self.broadcast_sender.as_ref()
    }

    pub fn validate_api_key(&self, key: &str) -> Option<String> {
        self.api_keys
            .iter()
            .find(|(_, v)| v.as_str() == key)
            .map(|(name, _)| name.clone())
    }
}

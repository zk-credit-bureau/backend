use std::collections::HashMap;
use std::sync::Arc;

use sqlx::PgPool;

use crate::auth::challenge::ChallengeStore;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub jwt_secret: String,
    pub challenge_store: ChallengeStore,
    pub api_keys: Arc<HashMap<String, String>>,
    pub soroban_rpc_url: String,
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
        }
    }

    pub fn validate_api_key(&self, key: &str) -> Option<String> {
        self.api_keys
            .iter()
            .find(|(_, v)| v.as_str() == key)
            .map(|(name, _)| name.clone())
    }
}

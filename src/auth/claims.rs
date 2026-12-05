use serde::{Deserialize, Serialize};

use crate::models::UserRole;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,
    pub stellar_address: String,
    pub role: UserRole,
    pub exp: u64,
    pub iat: u64,
}

impl Claims {
    pub fn new(user_id: &str, stellar_address: &str, role: UserRole, ttl_secs: u64) -> Self {
        let now = chrono::Utc::now().timestamp() as u64;
        Self {
            sub: user_id.to_string(),
            stellar_address: stellar_address.to_string(),
            role,
            iat: now,
            exp: now + ttl_secs,
        }
    }

    pub fn is_expired(&self) -> bool {
        let now = chrono::Utc::now().timestamp() as u64;
        self.exp < now
    }

    pub fn user_id(&self) -> &str {
        &self.sub
    }

    pub fn is_admin(&self) -> bool {
        self.role == UserRole::Admin
    }

    pub fn is_verifier(&self) -> bool {
        self.role == UserRole::Verifier || self.role == UserRole::Admin
    }
}
